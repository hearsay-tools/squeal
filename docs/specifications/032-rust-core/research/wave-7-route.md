# 032-134: History before engine admission

**Recommendation [inferred]:** Share the event drivers at the owner, not a
continuation across owners. Separate each committed prelude from the first
admission. Short private calls suffice for immediate effects, not receipts.

[Tree examined](https://github.com/hearsay-tools/squeal/tree/21757b25097d3ced0b8084ff776dd4ccf453b73b)
throughout (TS 0.1.811). D, H, C = `rust/crates/squeal-{daemon,hooks,cli}/src`,
T = `src/harness/shared`. Follow [123's loss cuts](wave-7-down.md). 117–121
are refusal stubs here, 133 a [brief](../tasks/wave-7.md#032-133-durable-turn-identity).
Proposed signatures and race tests below are not implemented or run.

| Question | Finding [read in source code] |
|---|---|
| Can the CLI call `drive`? | No. D `lib.rs` gates `service`, including `hooks/drive.rs`. Also gated: `receipts/{mod,reports,waits}.rs` current, matching revocation, lease id, abandon and extended waits. D `bin/squeal-dev.rs` installs the allocator. C does not. |
| Can a Ready clone serve an inactive root? | Lifecycle yes, general event no. D `service/{mod,registry,hooks}.rs`: tag 9 requires `active(root,id)` and `Engine::live`. Tags 10/11 end or open. Only `Registry::engine` returning `Ok(None)` proves no slot. Starting, draining and quarantine are occupied. An active but quiet handle is not absence. |
| Can an absent clone use 104? | For one open/end. D `lifecycle/client.rs`, `socket/lifecycle.rs` scope the pair, guard and writer pool to one request. The decoder rejects a Hook. D `invocation/{mod,exchange}.rs` requires Ready and an engine id even for a vote. |
| Can 133 restore a wait or report? | No. D `receipts/{mod,submission,waits,reports}.rs`: `Pin` compares Arc identity, enrollment starts at turn 0. The book owns the wait machine, exact held effects and three writer handles. `current` checks membership, not absence of a writer. |

**Verified by experiment, Cargo 1.100.1:** from `rust/`, `~/.cargo/bin/cargo tree
--offline --locked -p squeal-cli -e features -i squeal-daemon` shows only
default. Replacing `-p squeal-cli` with `--workspace --features
squeal-daemon/daemon-allocator` shows both features. Check standalone CLI as
in `.github/workflows/rust-parity.yml`, not just `rust.yml`. Graphs, not builds.

## Smallest shared boundary [inferred]

Suggested internal signatures, not new runner-host or shim messages:

```text
observe(tx, key, harness) -> Result<Option<Stamp>>  // consumer g + 133 epoch
prelude(settings, identity, op, by) -> Result<Committed>  // open, leave, record
Committed = {stamp, kind, prior_server?, prior_engine?}  // compare, not authority
admit(settings, hook, expected, by) -> Result<(Route, Reply)>
Route = Engine(server, registration) | History(server, epoch) | Private(pair)
drive(ctx: &mut Live, hook: &Hook) -> Result<Reply>  // unchanged
Live::observe(plan, purpose, decide) -> Result<T>
```

1. **D service/hooks and drivers.** Keep `drive/{step,effects}.rs` and its
   book, owner, pins, deadline and lifecycle calls. Replace mandatory handle
   and concrete fence with `Source::{Engine(&Handle),History}` and a fence
   enum implementing `lifecycle::Fence` plus check/bind/advance bookkeeping.
   Engine uses `hook_view::Owner::bind` and fresh or pending as today. History
   uses `hook_read::Mode::History(env)`, `endpoint=false`, independent presence,
   no denial based on current tests, promotion or nudge. Keep regression
   peek. No downgrade on failed refresh. Recheck after projection and
   encoding. Revalidate 122 guards in immediate jobs. Never recompute the
   displayed report at vote.
2. **D registry, supervisor and lifecycle.** A bounded history entry per
   literal root, distinct random epoch, settings and shared book on the real
   clone pool. Not an engine in Stats. `LiveFence::check` with `engine=None`
   checks only `accepting`. Compare entry identity under the same mutex as
   `register`. Before engine start, retire the book under that mutex, reserve
   the transition, then fence all three FIFOs outside it. Earlier enqueues
   finish before reuse, late enqueues fail. Quarantine on failure. Include
   history in shutdown, expiry and linked-session revoke/drain, not just
   `Registry::engines()`. Bound idle retention. Never keep `changing` through
   output: it excludes **all** roots (`service/hooks/{fence,expiry}.rs`,
   `service/supervise.rs`).
3. **D socket/invocation, C hook/provider.** Add a native-only outer request
   for prelude/admission and history controls. Validate version, clone,
   canonical retained root, literal settings, harness/session/agent and total
   frame size, not just the inner hook. Keep tags 9–11 strict. Return the
   chosen route with the first answer, not another Prepare. Keep original
   answer-family, budget and vote checks. Distinguish paired Opened(g) from
   an expected stamp on an existing prompt that may renew. A live greeting
   pins that server. A bound engine never changes. Stats is only a hint.
   Commands on a held route take the original identity and token, never
   a new lookup on another route.
4. **D private entry.** To avoid moving the gated subtree, let the configured
   `squeal-dev` handle one operation on an inherited socketpair. Branch before
   its JSON stdout wrapper. No bind, Ready, launch, detachment or `Service::new`.
   Give it a bounded frame, explicit environment, independent deadline, EOF
   cleanup and reap. D `invocation/watchdog.rs` can `_exit` the caller.
   Only missing/refused connect, exclusive `ServerGuard`, validated root and
   repeated absence permit writers. Check prior store first. Join writers
   before releasing lifetime. Do not fork under the guard. Use 114's scoped
   temp for childless reads only. Git needs a separate private worktree temp
   outside ownership (`hook_registration/environment.rs`, `stop_facts/tree.rs`).

## Handoff rules and barrier tests [inferred]

Keep original request identity and clocks. Across **unbound** operations only
carry confirmed durable observations as compare conditions, never a proof,
SQL patch, status, decision, clean HEAD, pin, lease, wait id or report. Under
`lifecycle::Owner::exclusive`, resolve the real consumer and local pin. Then
compare g, harness, 133 stamp and operation priors in one Main snapshot and
recheck that same pin with no writer in flight. Otherwise a prompt between
read and bind can bless an old observation with a new pin. Exclusion alone
only serializes lifecycle. Repeat checks at mutation. Reject malformed or
moved evidence. Discard speculative reads on owner arrival. Only before
sending the next distinct operation may an unbound observer select an
arriving engine. Never retry an ambiguous prelude, prepare, poll, vote, join
or group request.

Use D `hook_read::Request::observe` with `Plan::Facts` for independent
history hints. Sleep on the caller, **no** private `Pending` or `WaitId`.
Under exclusion rebuild from scratch before effects. A private `Step::defer` would
lose the parked machine. Separate any polling or Git before admission, then
reacquire and compare before dependent effects. Never accept SQL, patches or
a client's eligibility decision. Once admitted to 127 keep its exact route or abort.

**Write split** (D `settlement/NOTES.md`, `service/hooks/drive/effects.rs`).
Settle standalone silence directly. For fast Stop without speaking news,
use the resulting pin and revalidate before immediate count or child clear.
With news, nest those writes in the report. Slow `TakeHold` commits before
same-revision news. Only actual stream success or host acceptance can clear
owed registration or settle spoken news. Compare the original priors, Main
then code then lint. No atomicity across stores or retry of a partial commit.

Run each on initialized disposable scratch with no server and with only a
linked peer active. Inspect streams, exit, marks and the next two boundaries.

- **Open.** T `ensure.ts:registerFirst`, `prompt.ts`: preflight before
  registration, save exact header debt before ensure. Release first. Attempt
  allowed ensure even on open failure. A lost reply cannot authorize paired
  collection. A later eligible boundary repeats debt, not the lost request.
  Paid prompt never launches. Fail its output: reset survives; news stays owed.
- **Child.** T `stop.ts:138–163`, H `stop/fast.rs`: absent skips, fork only
  cleans up. For a registered real child, even active, commit `Leaving(at)`
  before stale ensure. Kill at ensure: mark survives. On confirmed return
  require the same g, turn and mark, skip re-marking. Block clears, otherwise
  depart only this child. With speaking news nest clear or defer departure
  until acceptance. Test resume during ensure and between vote and departure.
  D `settlement/turn.rs` clears Leaving on active resume without rotation;
  `consumers/slots.rs` stores only `{at}`. Same-ms re-mark can pass equality.
  Require a private per-mark nonce changed with the mark and compared even
  in `lifecycle/departure.rs`'s removal job, or leave this ABA open.
- **Slow before fast launch.** T `stop-{slow,decide}.ts`, D `stop_facts/mod.rs`:
  commit `RecordWait` on eligible registered main before budget check, even
  at max holds. Verify exact g and `Prior::waits`; this registration-wide
  slot is not a poll token. No launch or second record by slow. Start fast
  150 ms later, ensure, then End with handoff. Observe up to 3 s from original
  entry (2 s lookback), without parking on the disappearing owner. Admit on
  the actual owner, check handoff again. With edits, no news, budget and work
  still open at timeout, expect one slow hold. Without a matching record by
  500 ms fast decides (parallel hosts, first open hold).
- **Wait.** C `hook/provider/wait.rs`: keep the 116 lock through verdict.
  Grace is 10 s for registration, not engine readiness. Observe the first
  g and turn. Sleep outside any lane or lifetime. A wake hint requires a
  new reserved 129 read. Guard trim and timeout touch separately. Cancel
  locally before admission. Once parked, cancel only the latest
  rotating token; `Step::win/claim` must beat cancellation before effects.
  Race prompt then identical idle in the same ms, replacement, slow takeover
  and cancel during checkout: no stale wake or view advance. A lost token
  expires. Remove lock only on proven departure.
- **Arrival.** Pause after history projection, start an engine, then release;
  reject stale admission even if that engine already retired. Reverse the
  order at enqueue and verify drain. Sweep that session from a linked root
  during a stalled side write. No old vote, enrollment or cleanup reaches a
  successor. Preserve unrelated sessions. Include unsafe socket and busy
  lifetime: neither authorizes private execution.

## Still blocking [inferred, not parity exceptions]

- **Blocked output.** A private pair per vote loses the book. Retaining
  lifetime through a 2 s pipe stall can consume another hook's whole launch
  budget (D `invocation/{mod,streams}.rs`, `launch/mod.rs`). Neither works.
  A narrow experiment: suspend the *same* private book in the same
  one-event process after draining and closing writers,
  before replying. Drop the guard. No enqueue while suspended. Require an
  exclusive resume proving **no intervening owner**, e.g. a fresh
  cookie written by every foreground, inherited and private owner under
  the permanent lifetime lock. Compare before resume.
  Today's `launch/guard.rs` has no such witness.
  Only then attach new writers and settle that one unexpired vote against
  its original priors. Keep `drive/effects.rs:report_by` (at most the
  operation deadline, itself capped at 2 s in native exchange). Never send
  it to a successor. Race full stderr with peer launch, kill, expiry and a
  complete intervening acquire/release.
  Launch must progress. Invalidated output remains owed. Even unrelated
  acquisition could then repeat successfully displayed news. This needs a
  D15 decision and proof, not just 133.
- **Slow state.** H `stop/slow.rs` remembers handoff, elapsed group/down
  budgets and asked names **even without an endpoint**. After that point
  g and turn cannot reconstruct a poll. Test engine arrival after the first
  offline group observation. Restarting buys time and forgets skipped or
  already issued requests. Also start idle:
  D `delivery/mod.rs:204`, `settlement/bundle.rs` retake idle
  even on null Stop delivery. Silent settlement rotates before End. Slow
  pinned earlier can lose its turn after fast already deferred. Distinguish
  that exact fast handoff from an intervening prompt before claiming coverage.
- **Presence.** C `hook/engine.rs` collapses errors to `MISS`. A timeout
  proves neither absence nor `Ensure::Unavailable`. D `hook_presence` needs
  owner-side stop preflight and independent down evidence, not client-supplied
  findings. Requested stop skips launch, not consumer work. Registration
  grace is not a spawned engine. Run `preflight` at the owner; submit only
  its own `LegacyChange` after Git. Historical required-policy parity is 135.
