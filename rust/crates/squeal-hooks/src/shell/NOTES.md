# Native shell adapters (032-86)

Private fixture entry, not a launcher. All process, installation, time, root
and service facts are supplied. No I/O, daemon or database here.

## Next calls

1. Capture the original entry epoch for Stop. Read bounded stdin. Start a
   monotonic timer after stdin. Build `shell::Options::new(harness, command,
   |key| env.get(key).map(String::as_str))`. Supply `command: JsString`
   already quoted for display and `options.skill: Option<JsString>` for the
   available kept skill. The adapter does not copy files. `waiter_ms` and
   `write_ms` allow explicit fixture overrides. Call `shell::run(basename,
   &stdin, &options, &mut port) -> u8` with no `.mjs`. Return that exit code,
   even after a failed wake write. No extra stdout, stderr or newline.
2. Implement `Roots` on this invocation's `Port`. Use a separate private
   root registry, never TS session files or a new file under `squeal-dev`.
   Validate every `Location {root, common_dir}` against authorized scratch
   on locate and get. Only resolve relative paths against explicit inputs.
   Keys are session or `session + NUL + agent`, **not** filenames. Forget
   of a parent clears its child keys too. `end_session(input, locations)`
   receives the ordered distinct common stores for lifecycle end, without
   launch, not engine unregister. A second Claude project is only eligible
   if independently authorized. Keep the port scoped to this harness.
3. `Port::decide(&Call)` runs once for an admitted event. Preserve lifecycle
   registration before ensure when required, then `call.prepare(generation,
   started_ms, process)` builds the typed `Hook` for the pinned engine route.
   Use `Hook::encode` to validate before send. Never forward the whole `Input`:
   `event_name` stays local. Only the normalized event and explicit facts
   cross the port. Keep server/registration pins through bounded polls, preserve
   the original deadline, and map a miss to `Err(Fault(...))`, **not**
   `Answer::Silent`. Use only non-secret static error descriptions. The
   returned pair is `(Result<Answer, Fault>, Option<Port::Report>)`.
4. The owner returns the harness-specific `Answer` for the normalized
   `Event`. Wait progression, admission, service pins and effects belong
   there. The shell adapter adds the retained skill line and caps output.
5. For a held output, `write(Stream, bytes, Some(bound_ms))` returns true
   only on timely callback success (default 2,000 ms). `None` means no
   receipt waits. `verdict(report, accepted)` consumes the exact preparation
   once. A vote proves neither durable commit nor display. Never replay a
   lost mutation.
   Standalone silent effects settle on the owner: do **not** attach owed news
   to silence. Like TS `writeThenCommit`, an empty output set has no callback
   to wait for. An output failure does not roll back earlier immediate effects.
6. Antigravity PreToolUse: arm a real interrupt at `PRE_TOOL_DEADLINE_MS`
   (1,500 ms) after stdin, fail open silently, cancel the timer before stream
   writes. `elapsed_ms` drops late returns but cannot preempt a stalled port.
   Never keep an engine, map or SQL lock over a wait or a stream write.

## Evidence and limits

`tests/shell.rs` compares the entire 0.1.811 header and all 114 rows of
`test/contracts/hooks-shell/cases.jsonl` (23 entries). The injected port
round trips admitted prepares via the actual codec. The test projects the
TypeScript decision trace onto normalized events and checks identity, ordered
root effects, attempted bytes including split-pair escapes, exits and votes.
D15 (032-269): TypeScript also records its context close and flush callbacks
in different orders on preparation and write failures. Neither callback had
an effect in the native driver. Only those two steps are omitted from receipt
comparisons. `tests/shell/controls.rs` also exercises multiple
calls, shared common dirs, invalid slot keys, lone surrogates, skill placement,
JS waiter numbers and the deadline with a virtual clock.

Private exchange limits still apply (crate NOTES). TS parses any nonempty
session/agent string; the native scratch route refuses an identity that
cannot be represented uniquely before saving a root (NUL or LF, over 1024
units, explicit agent `main` colliding with absent agent). This is a private
input restriction, not a claim that TS rejects these strings. Keep the
no-root-mutation test. The exchange admits waits of 1..3540000 ms, not
arbitrary positive JS debug overrides. D9 parser depth applies. Bound raw
stdin separately before parsing. No proof of OS deadlines, pipes, process
exit, waiter locks, startup, registration, actual result freshness, durable
receipts, cancellation, installation or shipping gates. Prove these at
assembly with disposable scratch, including the next two eligible boundaries.
