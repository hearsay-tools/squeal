# 032-123: Who serves a hook when its worktree has no engine?

**Recommendation [inferred, versions below]:** Give native hooks a distinct
history-only owner path. Do not make consumer work depend on a successful
engine join. A one-call lifecycle owner cannot settle a later report.

Sources: [0.1.811 and Rust assembly base](https://github.com/hearsay-tools/squeal/tree/3f023981fe09521ff81a61d60d2a86db05fc0ed0)
(H = `src/harness/shared`, C = `src/core`, T = `test/harness/*.test.ts`,
D/R = `rust/crates/squeal-{daemon,hooks}/src` respectively), plus
[108](https://github.com/hearsay-tools/squeal/tree/92b023b825453e9fa3fc0fc87f2a30cce5699e7a/rust/crates/squeal-cli/src/hook)
(`provider.rs`, `engine.rs`; identical `src/`). All source findings and
inferences below use these revisions. 109 is a **plan** in
[wave-7](../tasks/wave-7.md), not observed service behavior. No probes or
live stores. Reproductions are proposed assertions, not test results.

## Routing cut [read in source code]

108 `Client::connect` gates non-start events on `has_store`. End uses
`lifecycle::call` only. Start and eligible missing prompt use 113
`open_with` (tag 11, native Open with exact settings), then attempt ensure
within budget even on open error. A lost open reply stops before join;
ensure starts a clone, not this root. Otherwise compare any live incarnation,
then attempt `Register { replace: None }` even on explicit refusal or Miss.
Miss is silent; Opened passes generation **only after join succeeds**.
Tool and ordinary main Stop also ensure/join. This waits for Ready, not TS's
spawn return. There is no requested-stop gate here.

Remaining existing-only events need `Existing::lookup`: Ready **and** active Stats
row. Missing socket, Starting and Ready for a linked peer alone yield no
binding. Only Wait loops. `Provider::connect` cannot return an offline route:
`None` means silence, `Fault` a miss, `Binding` requires server and engine
registration through tag 9 prepare, polls and vote (D `invocation/NOTES.md`).
Tag 10 lifecycle has no general prepare. D `service/mod.rs:130` refuses all
three variants here. Even planned 109's per-engine authority leaves this hole.

## Minimal contrasts [read in source code; expected checks inferred]

Use initialized disposable scratch, usable main store, registered generation g
with text already delivered (paid) unless noted. Repeat with no server and with a live clone serving only a peer.
Compare to the named TS fixtures. Capture launch/join calls, both streams,
exit, turn, slots, view and roots before output and at the next two boundaries.

| Input and source | TS order and effect to preserve without an engine |
|---|---|
| Main or child start, stale heartbeat. H `session`, `owed`, `ensure:registerFirst`; C `delivery/register`; T `register-first`, `register-fails`, `registration-owed` | Check stop first. Main startup/resume sweep siblings; kept compact/reload preserves an existing view, primer only where applicable. Otherwise seed registration and primer debt **before** ensure (resume: no primer). Kill there: debt survives. Registration throw still tries ensure. Ensure throw leaves debt; ordinary `unavailable` still hands over. Clear debt only with accepted output. Configured but unusable store: ensure only, no primer. End never launches. |
| Prompt, including noninteractive. H `prompt:turnNews`, `owed:sayOwed`; T `user-prompt-submit` | Existing: **no ensure**. If owed, repeat registration in-turn with the same primer choice, not a delta (new g in Rust). Otherwise start turn and deliver. Missing: only eligible prompt registers in-turn then ensures when down. |
| Tool after loss of daemon. H `deliver`, `ensure:startingAfter`; T `hung-daemon:88–153`, `not-validated:181–235` | Ensure if stale **first**. Missing or owed: register or repeat in-turn and return header instead of delta. Paid: deliver delta, then edited warning as below. A returned `unavailable` does not erase the boundary. |
| Real registered child, even active. H `stop:138–163,195–330`; C `delivery/expiry`; T `subagent-leaving`, `codex/subagent-stop` | Commit leaving **before** stale ensure and fast wait. Kill at ensure: mark survives for expiry after 10 s. Block clears mark, keeps child/root; active child cannot reblock. Otherwise unregister, forget root, Claude can speak context, Codex suppresses nonblock. Absent child: nothing. Claude fork: silent old-child cleanup only. R `stop/fast.rs:enter` distinguishes these; 108 requires an engine for all. |
| Main Stop. H `stop`, `stop-decide`; T `stop-first-last`, `stop-retry-bound` | Normal (including active Claude): stale ensure, fast pending wait capped at 1500 ms, no group wait. Missing registers in-turn at Stop, no text debt, speaks registration only for known failures. Active Codex/Antigravity quiet: absent skips; else no ensure, fast pending wait or news, but required holds still apply. Speaking keeps turn; silent end saves pending **and untold** files/keys, revision and runner refinement, handoff iff required. Guard revision for blocking rules, block after three misses. Nudge pending lanes only via an endpoint. |
| Antigravity abort/limit or `fullyIdle:false`; Codex Interrupt. `src/harness/{antigravity,codex}/handlers.ts` | No ensure or hold. End registered turn with same idle snapshot but **no** handoff. Guarded second entry skips. |
| Parallel Claude/Codex StopSlow. H `stop-slow`, `stop-required`; C `slow/stop-wait`; T `stop-slow-handoff` | No launch. Required main only. Record harness/version for registered g **before** checking hold budget. Nonquiet fast waits for that record before preparing news on first eligible open hold (500 ms from fast setup, not additive); absent record leaves fast responsible. Antigravity is sequential. Slow needs idle handoff since process start minus 2 s (wait up to 3 s) and budget. Proven unchanged skips. Ask each open group once within budget, no send without endpoint or for refinement alone. Recheck idle, revision and holds in writer. Bound 59 min or 10 s continuously down except live running start. |
| Before a tool. H `before-tool`, `deny`; T `pre-tool-use`, `test-command-deny` | No launch. Ordinary every-call resume retakes idle and clears leaving, preserves holds. With `interrupt.onRegression` an edit peeks only untold `PASS -> FAIL`, not first failure. Denial can use an observed regression without asserting currency; held peek loss leaves it owed. Current-test denial explicitly needs alive and current evidence: allow without it, do not spend slot. |

### Loss cuts on the direct TS path [read in source code; loss checks inferred]

Open with absent/stale heartbeat: C `delivery/sent-store:openSentStore` selects
`SendingConnection.writeDirectly`. `held-connection:transaction` makes **later**
main transactions savepoints of the same open hold. `prepared:startHold`
commits standalone null delivery at settle. Non-null waits for all nonempty
stream callbacks via H `hook:withContext`, `hand-off:writeThenCommit` (T
`hand-off`). Test with a failed pipe or kill **after decision, before handoff**,
then repeat with acceptance. Do not infer this timing from the final text.

| Cut | Lost output vs accepted (C `delivery/{delivery:298–305,370–422,485–540,turn}`, H `stop:decideTurn`, `stop-slow:decide`) |
|---|---|
| Paid prompt, idle, one hold, news | `promptTurn` resets count **before** hold, not idle. Loss: zero holds, still idle, old leaving/contact/view. Acceptance: `tellHeard` retakes idle, clears leaving, contact/view land. Null delta settles immediately. |
| Fast required block **with delta** | `newsText` opens hold **before** count. Loss: old count and view. Acceptance: one increment and news. Child block clear or nonblock unregister likewise nests behind a speaking delta: loss leaves initial leaving mark and registration. Codex suppressing child context can still commit on successful empty handoff. |
| Fast block **without delta** | Quiet or null delivery: count or child clear already committed even if reason output fails. At-Stop registration itself is immediate, not a held delta. |
| Slow block with news | Record, then `countStopHold` and `startTurn` commit before same-revision `newsText`. Loss: active and counted, view still owed. Acceptance also advances view. Moved revision: use decided status, not newer news. |

D `settlement/{turn,bundle}.rs`: `Action::Prompt` activates immediately,
`CountHold` is immediate, `TakeHold` matches slow timing. `Bundle::heard_at_stop`
does not count or unregister. Blanket immediate actions would change the
first two loss cases. R `shell/mod.rs:207` forgets the child root before
nonblock output, outside SQL. Also test a delayed ensure: H `waitForPending`
starts its wait **after** ensure; R `stop/fast.rs:enter` computes `wait_by`
from `started`. Passing entry time can shorten the wait and change the block.

## Evidence boundaries [read in source code; counterexamples inferred]

**Remedy is not service presence.** H `ensure:stopHeld`, C `delivery/stopped`,
T `stopped`, `until-start-spawn`: prove a per-root stop, including rowless.
`untilStart` survives edits and heartbeats until explicit start. Ordinary stop:
later heartbeat voids; failed/equal Git print holds; first print on null saves
and holds. On change recheck the exact mark under its lock or writer after
bounded Git; newer stop wins. Not 115's clean HEAD test. Skip ensure/join,
not consumer work. T `stop-stopped-daemon:65–190`: edited, pending lint,
requested stop skips open hold/wait, adds `squeal start` only beside fast
speech. Existing blocking lint still holds once even with pending. Stale
unrequested outage: first Stop tells down, next silent handoff yields slow
block at 400 ms with `squeal run lint --wait`.

Start with neither fresh heartbeat nor stop seeds `startingSince` **even before
an unavailable return**. After ensure, tool/Stop supply it only for `spawned`.
D `context/seed.rs` reads a Spawn mark, absent in 108's default Down. Preserve
registration grace separately from proof of spawn. Paid edited tool adds
`Not validated` every `unavailable` boundary if `readEditLine` still says down,
after delta, ahead of uncovered, without duplicating header death advice.
Not read-only, requested stop or spawn. D `context/{external,warning}.rs`:
`Presence::down` also sets `edit_down`; separate header, news and edit facts.
Timeout, hung lifetime holder, retiring root and peer Ready prove neither
requested stop nor death. C `daemon/ensure` can return `unavailable` for a
nonresponding daemon. TS can write directly when stale. Rust cannot take
over a hung owner. Reserve time for a read-only warning **only** on independent
paid/edit/outage proof; inaccessible writes or missing advice remain gaps.

**Wait without currentness.** H `waiter`, C `delivery/{turn:180–304,delta}`,
T `waiter:41–140`, `turn:79,121,208,224`: win 116 lock before 10 s grace for
**registration**, not engine. No launch. 108 also waits for engine within grace
then silently drops free. TS polls registered consumers, trims quiet resolved
or rekeyed obligations without touching seen, touches seen on timeout and
releases as gone on disappearance. Keep `waiter_lock::acquire` through vote;
`release(true)` only on proven departure, never ambiguity (D `waiter_lock/NOTES.md`).
Seed idle owing K, prior pass, committed stale or pending fail at K: wake on
stderr, exit 2. Changed failure fingerprint or recovery also qualify. K to L does not. Missing inventory differs from null;
legacy unsaved key is unrestricted. Unlisted first failure needs `newTestFiles`,
null prior after birth/history resolution, not retirement, observation no later
than saved revision if present. No liveness-only wake. Accept only selected
patch plus idle takeover, no global mark advance. Loss leaves idle and owed.
R `stop/idle.rs`, `news/{delta,attribution}.rs` support historical selection;
D `delivery/scope.rs` rejects Idle without Fresh. Use actual durable keys from
the paired history read, not synthetic Fresh.

**Hard conflict.** C `state/required`, H `stop-{decide,slow,required}` trust
stored current. Give slow Stop an edited idle handoff, requested stop and one
untold stored-current required failure. TS can block. D `context/proof.rs`,
`stop_facts/{files,mod}.rs` demote current, see open but no current failure,
so skipping open can lose that hold. Conversely a stored-current pass with
unrequested outage can become an extra open hold. Counts, checkpoint and
registration claims also need proof. Wave 7 forbids historical currency,
even at unchanged revision. Never downgrade a failed fresh attempt. These
are unresolved [D15](../spec.md) differences, not permission to promote.

## Follow-up split [inferred]

1. **Presence and preflight.** Supply trusted private root stop, launch and
   warning evidence (producer not established here). Split definitive failure
   from ambiguous transport. Add conditional child leaving before ensure,
   carry only confirmed g and exact mark into admission, reject resume or
   replacement, never mark twice or end the session. Preserve 114 seed/debt
   across ensure without transferring a receipt. Test lost open, launch and
   join separately, including zero-byte stores and a simultaneous newer stop.
2. **Live route.** Extend native provider/exchange explicitly, not fake tag 9
   registration or a weaker JS check. Bind server, canonical root, distinct
   history epoch, identity, g and turn. Recheck engine absence at admission,
   not from Stats. Validate literal settings. Use 114 `before_engine` and
   122 history mode. Under 109 serialize bounded per-root history admission
   with engine admission, using the same clone
   writers, lifecycle fence and restored g. Retire, drain and fence all three
   writers before reuse, including linked sweep. Quarantine uncertain fences.
   Test a held vote against root admission, same-ms replacement and expiry.
3. **Offline lifetime.** D `lifecycle/client.rs`, `launch/NOTES.md`: only
   missing/refused, exclusive `ServerGuard`, recheck and private pair. Keep
   104 one-shot for immediate work. Close writers before releasing and before
   ensure. Never advertise Ready: `launch::ensure` could return that dying
   owner instead of starting the service. For a terminal report test a separate short
   private pair retaining the **same** D owner through bounded output and vote,
   no SQL or map lock held. D `invocation/NOTES.md`: output alone can take 2 s,
   `_exit` skips destructors. Bound owner independently, reap on EOF/expiry;
   race blocked pipe with another root and launch. Even this can starve a
   short hook. If so, test shared private history dispatch with priority drain
   for launch, not a longer exclusive session. No private lifetime across
   Git, sleep or a long wait.
4. **Settlement and waits.** Extend 103 with reset-only prompt plus pin
   rotation and typed nested fast effects. Use `reserve` before projection,
   `offer` then exact `verdict` after output, `silent` only standalone. A
   negative vote or expiry leaves news owed; EOF is not acceptance. Check
   prior slots, generation, turn and authority; no recompute or replay on lost
   reply. Test loss cuts above and reverse votes. Add historical Idle selection.
   Race slow record before fast launch: simply dropping slow on engine arrival
   lets fast defer and **neither hold**. Separate pre-admission observation
   from pinned work. Sleep outside lanes, rotate wait IDs. Once pinned,
   never rebind a poll or report. Reopening 104 per poll cannot prove
   same-turn identity across idle/prompt/identical idle
   (D `receipts/NOTES.md`). How to fence that interval without a persistent
   owner is undetermined. Require a demonstrated continuous fence or keep this
   case open. Race wake vs prompt vs slow, same ms, replacement and cancellation.

D15: private transport and lock structure alone may differ if the above
invariants hold. Lost actions, timing visible on loss, extra launches, holds,
remedies, stored evidence, machine bytes and exit changes are substantive.
No parity waiver or launcher, producer or integration proof here.
