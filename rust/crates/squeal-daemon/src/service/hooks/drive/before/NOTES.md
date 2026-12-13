# Live Before (032-117)

`drive::before::run(&mut Live, Step) -> Result<Reply>` handles the normalized
`Event::Before` on the existing service route. No new types or wire fields.
The service pins the worktree, registration, harness, consumer and receipt
turn. No consumer means allow without opening one. No retries on refusal.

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
  refund it. A full `Owner::refresh` can wait behind unrelated active work.
  Join 136's settled-proof acquisition here when available. Do not treat
  inspection as proof or retry a failed refresh as history.
- Edits: 122 observes only 110's regression peek under reservation, not the
  general boundary. A silent immediate bundle revalidates the original guard.
  A speaking peek or Pi handed-debt clear holds the exact bundle for 127's
  verdict, even when the latter has no text. Do not refresh at vote. The
  unrestricted next delta in the tests comes from the actual durable view,
  not a second event driver. History without a live engine is separate.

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

## Wave 8

106 can recognize pytest, but the Wave 7 engine has no pytest producer.
Unlike TS, `run` deliberately skips pytest evidence and cannot deny these
commands. Keep shell resume/skip without starting Node. When native proof
exists, remove the `Command::Pytest` exclusion and test current denial and
withdrawal with a real Python result and no JS host. No launcher or timing
parity claim here.
