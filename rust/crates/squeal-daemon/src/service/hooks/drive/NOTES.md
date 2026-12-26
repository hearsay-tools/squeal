# Live hook controls (032-127)

Private scratch service, `daemon-allocator` only. Keep the [109 caller](../../NOTES.md)
and [103 settlement](../../../settlement/NOTES.md). No offline enrollment,
wire change, extra connection, retry or event decision here.

## Driver entry

Adapters in `drive/<name>.rs` use `super::*` and
`pub(super) fn run(ctx: &mut Live<'_>, mut step: Step<'_>) -> Result<Reply>`.
117 `before`, 118 `boundary` including Ping, 119 `fast` including Settle and
both child Stop forms, 120 `slow` including guarded StopSlow, 121 `idle`
including guarded Stop, Interrupt, EndTurn and Wait.

- `step.entry().harness`, `step.prepare()` (original `&Prepare` including process)
  and `step.entry().handed` survive Poll. A missing pin is not authority to park.
  Use `ctx.adopt` only on your own open. No unpinned grace or second lookup.
- `let clock = step.entry().clock;` Pass `clock.started()` to H **once** and
  `clock.now()` to each poll. Entry epoch is clamped to the initial trusted
  time. Setup counts. Only monotonic elapsed time advances that timeline.
  `clock.by(by_ms).min(ctx.deadline)` for an external substep, never a new
  budget. `ctx.deadline` is already the lesser of the operation and overall
  bounds. Do not retain the short socket deadline as a long wait's expiry.
- Fast: entry + 2 s. Slow: entry + 1 h, not an extension of the 59 min
  group cap. Idle: entry + requested timeout (at most 59 min). Claude alone
  gets 2 s more for `TouchSeen`, **not** to claim a wake. Only Slow and Claude
  idle use `wait_until`; 95's public `wait` stays capped at 59 min. Host
  deadlines can be shorter. Neither the clock nor a lease interrupts a
  filesystem stall or cancels an already submitted writer ticket.
- `step.state_mut()` is `None` initially. Return
  `step.pending(ctx, State::Fast(machine), retry_ms)` or `Slow` or `Idle`
  with the H `Fast`, `Slow` or `IdleWait`. On Poll mutate that same machine
  and return `step.defer(ctx, retry_ms)` for Pending. Retry 1..1000 ms, no
  server sleep. `step.cache_head(Option<String>)?` once, max 128 allocated
  bytes. `step.clean_head()` distinguishes untried, `Some(None)` and a head.
  The H request cap applies before dispatch. Slow refuses to park more than
  1024 requested groups or 256 KiB of retained group strings. It never
  forgets a request to fit. This bounds retained inputs, not transient reads.

## Cancellation, writes and output

- A checked-out poll can still lose to cancellation. No irreversible effect
  until `step.win(ctx)?` for an intermediate effect (e.g. group requests or
  trim), `step.finish(ctx)?` for terminal no-news, or `step.claim(ctx)?`
  for a reservation. Win consumes the token. After the intermediate action,
  `defer` re-arms on the original turn and deadline, or fails if superseded.
  Never keep a reservation between polls. Abort on **any** error. Drop cleans
  up the exact old wait even on failed transfer. A lost rotated token expires.
- Use `let lease = step.claim(ctx)?;` before reading the view that will be
  shown. Re-read after the poll precheck. Always use `claim` for wakes: it
  additionally limits the report to the news window. `reserve(ctx)?` is
  for independent non-wait reads. A report expires at the earlier of 5 s
  and the current operation bound. `lease.abandon()` or drop on error.
  Only this pin's Preparing phase is cleaned, even beside a busy writer.
- `immediate(ctx, action, check)?` for independent 103 actions, including
  `RecordWait` before the first Slow poll. `lease.immediate(ctx, action,
  check)?` transfers a reservation directly. Match `Applied::Done` vs
  `Applied::Moved` (only a confirmed guarded End miss). `check` is owned,
  read-only `Fn(&Transaction) -> rusqlite::Result<bool> + Send + 'static`.
  Supply the real writer guard and recheck external evidence. Never wait
  inside SQL. Call `checked(&reply)?` on the complete intended reply **before**
  spending an immediate denial or other output-dependent action.
- `lease.silent(ctx, bundle, check, reply)` for standalone silence;
  `lease.offer(ctx, bundle, |report| Reply::...)` for a held answer. Both
  return `Result<Reply>` and validate generation, report and full encoded
  H envelope (1 MiB) before transfer. Drivers still own answer family,
  evidence, renderer and host caps. For a departing child's held
  answer, use `Decision::depart` in `fast/decide.rs`. It rechecks the guard
  and calls `bundle.end_marked_child_after_acceptance` with the original
  leave stamp. On acceptance `committed` in `effects.rs` advances the pin
  before `ctx.end_marked_child(stamp)`. Rejection, expiry and a child
  identity by itself never instruct departure.
- A superseded side CAS is a no-op. A definite side error refuses after
  the main decision; no cross-store or departure atomicity. A lost accepted
  ticket leaves the slot quarantined even if it later commits. Revoke and
  drain under lifecycle exclusion before reuse. No replay on any lost reply.

## A subagent that has changed nothing (032-900)

- `reader.rs` keeps such a subagent out of all news, blocks and required
  groups after its start message. `Slot::Reader` (`reader:<worktree>` in
  `meta`) holds one entry for each. No entry: today's rules, also after any
  doubt. Only `consumers/evidence.rs` makes one, at a SubagentStart; a parked
  subagent takes its own up again.
- Three doors: `reader::before` in `before.rs`, `reader::hears` in
  `boundary/ordinary.rs`, `reader::ends_unheard` at the end. The last is in
  `fast_after_leave`, not in `fast::run`: a real SubagentStop is marked by its
  hook process and enters through `native.rs`.
- The entry names the engine that ran at the SubagentStart, by its start time.
  It counts only while that engine runs: one build has then watched the whole
  time. After a restart, under another version, or at an end that no engine
  sees, today's rules hold and nobody has to undo anything. The changes that an
  engine finds as it starts count as changes (`context::changed`).
- A silent answer marks nothing as told, so the first edit brings all of it,
  each item in its latest state. It counts as contact.
- Claude Code starts the PreToolUse hooks of calls that run at once together.
  One takes up the turn and the others are refused, some before any driver
  runs: their turn is old. So each hook stores its part before it takes up the
  turn, in one writer job (`Authority::beside`), and the revision also for a
  tool that only reads: the hook after the calls can rely on it.
- "Changed something": an edit tool, at once. Any other tool that is not known
  to only read: when the worktree has a new revision made between the call's
  PreToolUse and 2 s after its end. A process that writes later is not seen
  until the next such call. Beside another agent's edit a reader can count as
  an editor. The denial of a test command at PreToolUse stays: it answers the
  agent's own call.
- Fixtures that need a subagent with news use `Case::editor` or
  `Pair::child_edited`; both leave its turn as its start left it.

## Test seam

`tests/service/driver.rs` is a child of `hooks_test` in `--lib service::`
with `Fixture::new()`, `open`, `f.register()`, `prepare`, `in_turn`, `end`
and a real scratch service. Its `control.rs` shows `Service::event` with
`Step::take(ctx, hook)?` in the callback for one synthetic driver step,
then real `dispatch(Request::Hook { .. }, end())` controls. Set `started_ms`
to current entry time for deadlines, not the fixture's placeholder `1`.
Use `hooks::drive::{Step, State, immediate, reserve, Applied}`. Exercise
`dispatch` directly for your wired decisions. These tests do not establish
transport, host display, event parity, group execution or launcher timing.
