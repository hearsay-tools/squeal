# Stop policy (032-94)

Private, pure `squeal_hooks::stop`. Integrate 032-86's manifest/lock first
(`squeal-keys` for stored fingerprint equality). No client decision fields,
SQL, store codec, runner calls, polling thread or delivery formatting here.
`tests/stop.rs` and `tests/stop/` use synthetic clocks and observations.

## Drive one step

* Start once on Prepare. Use entry epoch `started_ms` checked against trusted
  time, never a future timestamp to extend a deadline. Use nondecreasing
  `now` in ms on that same timeline (charge dispatch, then use monotonic
  elapsed time). All `by_ms` are absolute. Keep the original overall deadline
  and intersect it with each host, operation and transport limit. Inputs
  `wait_ms` are finite policy numbers. Polls use integer ms, rounding the
  final fractional interval up; requests use only remaining whole ms.
* Put `Fast`, `Slow` or `IdleWait` in 95's continuation, **not** an outstanding
  service call, transaction, report reservation or map lock. `Pending`: send
  `Reply::Pending` with `retry_ms`, return the lane, client sleeps. Never
  restart on Poll. Drop on cancellation, authority loss or terminal action.
  A missed call is not a silent answer. Never replay an ambiguous mutation.
* Pin server, engine registration, root, harness, consumer, generation and
  turn across all steps. Use a unique `View.turn` epoch per active stretch,
  not revision or wall time. Keep it through silent end and idle trims.
  Rotate on **every** prompt, including in-turn and same-ms, and on retaking
  idle (tool resume, hold, wake). Fence at writer submission and recheck
  before returning. Do not copy a turn epoch into the TS slot. Replacements
  and restarts must not inherit continuations. `Take::Prompt.holds(n)` resets
  to zero, `Resume` keeps n, `Hold` increments it. A fast required block
  counts without needing a new prompt. End/trim keep the count. Clear leaving
  on tool resume, including when already active.
* Compute terminal decisions on fresh writer facts, not a precheck, with the
  turn, marks, holds, keys and revision still matching. Recheck after engine
  projection. Never reuse a connection-local marker across snapshots. A read
  error, stale projection or incomplete selection is not proof of no work.
  No wait or external I/O inside a transaction. Fetch side-store evidence
  independently and condition acknowledgments on exact prior marks.

## Supply these facts

`View`: read idle, handoff timestamp, holds, live revision, daemon state
and endpoint presence independently. `Starting` requires a live running
start. Down without that proof is `Down`; only a down daemon with a stop
mark is `StoppedByRequest`. `Edits.since` is the recorded registration
revision, including preserved registration after consumer expiry. Match the
same daemon that had already scanned at registration, or supply registration
HEAD and the clean HEAD from `ReadTree` (once, outside SQL, bounded status
including untracked files then HEAD, failure gives None). Preserve this
reading for this call only. An ignored edit while unobserved remains outside
that Git proof, as in `src/harness/shared/no-edit.ts`.

`Required`: resolve policy for this root and entry. `tests` is the ordered
`PolicyFacts` test names with `stop_requires`, including default `slow` if
required. `lint` is the distinct required owners of enabled tools, in tool
order. Supply `max_holds`, `group_texts` (checks key) and raw runner listing
pending in `refining` even without required tests. Supply owner names per
listed noncurrent test and pending/stale lint check in store order. Unknown
lint alone is not open. Keep names/subjects, listing runners, pending counts
and order in the matching read for rendering. Use the actual inventory key,
verified checks/outcomes and withdrawals, not daemon pending or revision alone.

For `untold_tests`, pass each required **current** failure through
`untold(&roots, fingerprint, prior_fail)` using its check identity in the
consumer view. Supply explicit `TempRoots` as for 88. No prior failure =
`None`; told failure with null fingerprint = `Some(None)`. Keep stored UTF-16
and D14 producer fingerprints. Use **all** untold lint failures from 89,
not its five displayed lines. Separate `blocking_lint` for required tools
from `FastRead.other_lint_failure` for the rest. Open groups precede failures
unless stopped by request. Advice: preserve `Reason` order, `Reason::command`,
`Hold::commands`, `Hold::pending_before` with each group's running flag and
`after` counts, `last`, `Report::stopped_command`. For `RevisionChangedThrice`
name the last decided revision and advise stopping again to decide at newest.
Never print an unverified result or infer the current state from history.

## Calls and effects

1. `enter(harness, &event, registered, turn, started, wait_ms)` for Stop,
   SubagentStop, Interrupt, EndTurn or Settle. Handle Skip, Unregister and
   plain End directly (no handoff). On Fast apply `mark_leaving()` before
   `ensure_if_stale()`. `fast.poll(now, &view, &required, &read)` takes
   `FastRead`: fast pending excluding group lanes, worktree hold, pending
   lane files, matching waiting record, known-failure policy and current
   failure, full policy and checkpoint at this revision, enabled blocking
   complexity and newly-over evidence, other blocking lint. Quiet main skips
   ensure, fast wait and news, not required holds. First open hold waits up
   to entry + 500 ms for the record **before** `PrepareNews`. Never reserve
   across these polls. At `PrepareNews` register missing main in-turn or
   prepare 88/93 Stop news. Set `registration_failures` for first registration
   with known failures, `news` for an admitted delta. Poll again immediately.
   `Speak`: reasons mean block, otherwise news. Apply count/child flags;
   hand off only exact prepared views. `End`: condition on `at_revision` when
   present. On confirmed revision miss only, `end.moved()` returns the third
   miss block or None to poll again. No nudge until success, then at most
   100 ms if requested. `Cancelled` is not a successful End.
2. Only unguarded main StopSlow: `Slow::begin(harness, started, turn,
   slow_wait_ms, &required)`. None is silent. On Some, immediately record
   the waiting harness/version if registered, even on sequential Antigravity
   and before checking the hold budget. `Record::matches` is for the same
   consumer's slot, registered time, enclosing generation, harness key and
   exact version. Clear on re-registration/resume, preserve on compact. A
   missing registration cannot authorize a hold. `slow.poll(now, &view,
   &required)` pins the accepted handoff. After handoff and any Git read,
   one group budget (max 59 min) includes all requests, bounded also by entry
   + 1 h. Request the returned groups once in parallel by the shared deadline:
   `slow` means run-slow, other names mean run-group, including lint. Engine
   file promotion is not that API. Repoll after dispatch. On `TakeTurn`
   atomically take the same idle turn and count one hold **before** output.
   Prepare news only at `hold.revision`, else use that decision's saved status.
   Lost output does not undo this turn/hold. Never vote away newer news.
3. `end_turn(&files, revision, refining, pending_only, handoff_ms)` inside
   end: `Files` keyed by UTF-16 project NUL path, including pending states,
   queued/running keys and currently undelivered delta files. Only continued
   OpenCode uses pending-only. Stamp only a requested silent Fast handoff.
   Serialize `Idle` in TS order, preserving null vs missing saved keys.
4. After winning exclusive waiter ownership `IdleWait::new(started, timeout_ms,
   turn)` (None for registration grace). `poll(now, view, &idle, &files,
   &entries)` takes None only on proven absence; pin the first registration.
   Use exact owed files and, if listing was pending, unseen first observations
   after birth-mark resolution. Recheck under the writer guard. Pending with
   trim patches only that slot, without touch. `TouchSeen` on timeout is not
   delivery. `Wake` indices select just that report. Serialize the turn claim
   against slow takeover and prompts; a held wake reserves that decision only
   through its verdict. Commit the spoken view and resume on acceptance.

## Limits and differences

TS checks idle again but does not prove identity after idle → prompt → idle.
The wave's stronger turn fence rejects that old wait. TS starts the handoff
poll window after setup; here the 3 s window is anchored to entry, accepting
a stamp in `[entry - 2 s, entry + 3 s]` even on delayed dispatch. The fast
pending cap and registration grace also charge dispatch. This preserves the
original entry budget instead of buying time on each remote call. Tests pin
these boundaries, expiry, command spelling and ordering. These are explicit
wave constraints, not prose waivers. No output byte parity claim here.

Still prove at assembly: actual eight parked socket calls plus foreground,
writer/receipt exclusion including a rejected wake, registration and turn
rotation across instances, scratch side-store evidence, real group requests,
host timeouts, command rendering and process receipts. A pure test showing
independent parked states owns no transport resource and cannot prove those.
