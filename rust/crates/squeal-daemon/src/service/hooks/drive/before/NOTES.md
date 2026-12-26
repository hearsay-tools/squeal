# Before (032-117, 032-194)

`drive::before::run(&mut Live, Step) -> Result<Reply>` handles the normalized
`Event::Before` on the existing service route. No new types or wire fields.
The service pins the worktree, registration, harness, consumer and receipt
turn. No consumer means allow without opening one. No retries on refusal, but
for the read of an edit below.

- Ordinary calls need no evidence. Resume clears idle and leaving, not Stop
  holds. Pi does not resume a shell call, even on denial. A shell miss or
  spent slot needs no refresh. `Handle::last()` returning `WouldBlock` means
  no first observation yet: a recognized command cannot spend and takes the
  same resume/skip path. Ordinary resume does not depend on readiness. A
  retired handle, lost pin or failed writer is still a refusal.
- Test commands: 106 recognizes before evidence. During a flight, inspection
  can only rule out a denial (incomplete selection or pending selected file).
  Only 111's fresh `cut.command` with live presence, owner confirmation and
  both SQL guards can authorize 103's immediate spend. Output loss does not
  refund it. `Owner::fresh` (136) also checks settled selections during an
  unrelated flight. Never treat inspection as proof or retry a failed
  refresh as history.
- Edits: first the store is asked whether it has a regression at all, and
  without one the hook ends there (032-634, `hook_read/NOTES.md`). Any doubt goes
  on to the peek. An engine that does not answer in time, as during a listing,
  leaves it to the recorded results, under the limits of a tool hook
  (`Owner::answers`, `Mode::Unanswered`): the regression is told as not
  confirmed (032-630). Before, that hook waited 1.8 s and told nothing. 122 observes only 110's regression peek under reservation, not the
  general boundary. A silent immediate bundle revalidates the original guard.
  A speaking peek or Pi handed-debt clear holds the exact bundle for 127's
  verdict, even when the latter has no text. Do not refresh at vote. The
  unrestricted next delta in the tests comes from the actual durable view,
  not a second event driver.
  When the results move during a read, or the engine has not published what
  moved, the hook reads again (`reread::again`). The second result of a new
  failure (032-904) comes just when the next edit asks. Refused, that edit went
  through, and only the hook after it told the failure (032-954, 032-958). If
  the engine does not answer the new read, what is recorded is told as not
  confirmed. A new read starts only when one like the last ends within the
  0.6 s that this hook waits for a silent engine, so beside a slow engine it
  gives up as soon as before.

## Without an engine (032-194)

After checking the native Prepare and its prior on the original call, pass
`Event::Before` to `hooks::drive(ctx, hook)` on either `HistoryAccess::admit`
(`history.call()?`) or `Private::with_call`. No poll. Encode inside the
callback and keep the final authority checks. This driver does not enable
that route in `admit_native`.

- Commands take the ordinary per-harness miss path. No cwd lookup, launch,
  Git command, Fresh or denial spend. For edits use the same policy and
  `Event::Peek` with `Mode::History`, no endpoint and skipped ensure. A
  stale observed regression can interrupt. A first failure cannot. Never
  substitute history on a failed live projection. Missing trusted presence
  (including a fresh retained heartbeat without a live view) can refuse a
  peek. No synthesized outage warning or housekeeping on Before.
- The edit waits for its turn and reads again as beside an engine. Refused, it
  went through in the moment in which another session ended its turn (032-997).
- Immediate resume and silent payment use 182's mutation fence. A report
  holds the exact view and turn effects. Use `HistoryRequest::Bound` with
  the issuing peer epoch for Verdict. Privately suspend the same book with
  the exact pin and report **before** output, then use its one verdict.
  Close immediately without a report. Output loss isn't acceptance. Neither
  a lost vote reply nor a changed owner authorizes replay.

## Adapter requirement and reproduction

Send an **absolute tool cwd** independently of the registered worktree. The
wire has no second base directory. TS `shared/deny.ts` resolves a relative
path against its process cwd before realpath. The daemon cannot safely
substitute its own cwd or the registered root. A relative input here is a
recognition miss, not proof of a different worktree. 106 realpaths absolute
inputs and checks containment. The root supplied as its base is unused for
these paths.

- Native: normalize Claude/Codex `Bash` input cwd and Antigravity
  `run_command` nonempty `args.Cwd` (otherwise input cwd) against the explicit
  hook entry directory used by the fixture, not an inferred session root.
- Shims: Pi `bash` uses the session's `ctx.cwd`; OpenCode `bash` resolves
  `workdir` or `.` against `host.directory` as in `opencode/hooks.ts`.
  Without a trusted base, retain the miss.

Reproduce with `tests/service/before/adapters.rs`'s five-harness sequence:
use the scratch root as entry directory, a settled `nodeTest` project with
`x.test.mjs`, `testCommand.denyWhenCurrent: true` and a new consumer. Send
`$SQUEAL_PEER_NODE --test x.test.mjs` (substitute the configured executable)
on the shell tool above with `cwd: "."`. TS resolves to the root here;
the unnormalized daemon event allows without spending. With that absolute
root instead, the daemon denies once (`Deny` native, `Reason(Some)` shim),
then allows twice. Never retarget a linked worktree's generation.

## Native pytest (032-280)

Recognized pytest calls use the same test-command reservation, fresh proof
and guarded spend as JS. An unproved selection allows without spending;
Pi stays idle on a shell miss. A registered native worktree needs neither
a session Node nor a JS host for this path. History still cannot deny.
