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
   `event_name` for Claude context, transcript, turn id and batch tool list
   stay local. Keep server/registration pins through bounded polls, preserve
   the original deadline, and map a miss to `Err(Fault(...))`, **not**
   `Answer::Silent`. Use only non-secret static error descriptions. The
   returned pair is `(Result<Answer, Fault>, Option<Port::Report>)`.
4. On the decision side `Call::dispatch(&mut impl Decisions)` maps the
   normalized `Event` to the shared operations and a shell `Answer`. Supply
   the same harness, scratch location, display facts and the authenticated
   session/agent in `Input` (absent agent for main). Start source is in
   `Event`, not a second wire field. `before_tool` loads policy, recognition
   sees `Bash` before `open`, then regression precedes current-test denial.
   Bind these methods to 90's policy and recognition, not extra socket calls.
   `Consumer` and `Command` are the implementer's types. `Stop` is news,
   block or silence; `dispatch` applies the harness control, including
   Codex child suppression. Do not send an already capped/skill-prefixed
   shell reply. The shell adapter, not the header producer, inserts the
   retained line. `dispatch` is synchronous; wait progression, admission,
   service pins and effects remain owner responsibilities.
5. For a held output, `write(Stream, bytes, Some(bound_ms))` returns true
   only on timely callback success (default 2,000 ms). `None` means no
   receipt waits. `verdict(report, accepted)` consumes the exact preparation
   once. `close` then `sent` release the local context and finish sends;
   a fault inside `withContext` flushes before close instead. A sent call
   proves neither durable commit nor display. Never replay a lost mutation.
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
round trips admitted prepares via the actual codec, then uses production
`dispatch`. Only the test implements scripted decisions, root and receipt
tracing. The contract checks ordered arguments, attempted bytes including
split-pair escapes, exits and receipts, not just parsed output. No D15
exceptions in these cases. `tests/shell/controls.rs` also exercises multiple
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
