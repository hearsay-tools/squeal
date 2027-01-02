# Native invocation (032-100)

Private, one shell event per process. No launcher, installation, service,
root persistence, SQL or endpoint discovery. Requires 032-96's rotating
`Pending` check in both socket directions. See H `src/shell/NOTES.md`, D
`src/{socket,scratch,receipts}/NOTES.md` for the other boundaries.

## Assembly

1. Capture the original entry epoch ms and an absolute monotonic host deadline
   together, **before** stdin and setup. Supply the actual host budget (e.g.
   2 s for Claude PreToolUse, 5 s for Antigravity PreToolUse, 3600 s for
   waiter and slow Stop), not a fresh allowance after each step. The service
   still owns shorter policy windows, including waiter timeout and its final
   touch. Supply trusted display, installation and process facts, not values
   inferred from the daemon. Return the exit byte without any other output:

   ```rust,ignore
   let entry = invocation::Entry {
       name, // basename without .mjs
       options: &options, // squeal_hooks::shell::Options, including harness
       process, // Option<squeal_hooks::Process>
       started_ms, deadline, cancelled: &cancelled, // per-call AtomicBool
   };
   let exit = invocation::stdio(&entry, &mut roots, &mut provider,
       |bytes| gate(bytes)).exit; // 99's gate, or |_| true on ungated entries
   ```

   `roots: impl shell::Roots` must return only validated canonical scratch
   `Location`s for this harness. The gate sees original bytes before parsing
   or routing. Keep its explicit installation and cwd inputs separate from
   the mutable roots object. Neither gate nor provider should log inputs.
2. Implement `invocation::Provider`. `prepare` runs once on a routed event.
   Revalidate `call.at` against the authorized clone.
   Use `call.event`, `call.harness`, `call.input.session`, agent (absent =
   `main`), `entry.process` and the original clocks. Only the normalized
   request goes over the socket. The provider owns event-specific lifecycle
   and ensure ordering. In particular open a start with its source **before**
   ensure on a prior usable store. Release a temporary lifecycle owner
   before ensure. Preserve its generation, not a receipt. Do not reseed in
   prepare. `Ok(None)` means deliberate silence (e.g. ensure only, no prior
   store). Use `Err(Fault("..."))` with fixed, non-secret text on a miss.
   No retries of uncertain mutations. Respect `by` and cancellation throughout.
   `resume` is the one exception: `Event::Wait` only, on a Poll lost before
   any Answer, with a clone of the original Admission (032-398). See
   `waiter_lock/NOTES.md`, "A lost owner". The default refuses.
   `daemon_news` is for what the daemon cannot say itself (032-902). Asked for
   a start or a tool call only, after the exchange: without an answer for "it
   hangs", with one for "one answers again". Its line goes before the daemon's
   own text and never into a vote. `unheard` follows a write that failed.
3. Return the admitted `Prepared` as described below.
   Set `kept` only from `LifecycleReply::Kept(g)` for the paired main
   compact/reload with that exact generation. It is not a delivery vote.
   No client rebind. A new connection for every prepare/poll/cancel/verdict,
   same validated root, server, registration and consumer. Pending replaces
   the last wait ID. Sleep outside socket lanes. Check the original answer
   family and any explicit generation even after polling. Refuse Pi and
   other unexpected variants. Only a pinned Codex real child may have a
   held silent answer (032-166).
   The service must pin the live generation, turn and exact effects to tokens
   and recheck through settlement. An answer is not proof of freshness.
4. `end_session(&mut self, input: &shell::Input, locations: &[shell::Location],
   entry: &Entry) -> Result<(), shell::Fault>` is **instead of** prepare.
   End across the ordered distinct clones, under the one entry deadline.
   Lifecycle only, no ensure, launch or engine unregister.

## Native provider join (032-178)

Implement `Provider::prepare(&mut self, request: Admission<'_>) ->
Result<Option<Prepared>, shell::Fault>`. `call()`
supplies the original shell `Call` and retained `at`. `entry()` and `by()`
supply the original clocks, cancellation and decision bound. `hook()` is the
validated unpinned Prepare after Before normalization. For each distinct
prelude use a clone of that hook with the same settings, identity, deadline
and cancellation. No admission after an uncertain prelude. Do not send a
separate Prepare or substitute a new client after loss.

Return `Ok(None)` for explicit silence or, as the **last** provider step:

```rust,ignore
request.admit(client, engine, prior, generation, kept).map(Some)
```

- `client: invocation::native::Client` as in [161](native/NOTES.md). The join
  checks scratch clone and literal settings root against the retained location
  and caps the client deadline at `by()`. Use `engine: Option<String>` only
  for the exact engine registration. The provider owns authorization, presence,
  prelude ordering, selection of Ready vs confirmed absence and any waiter
  guard through output. No automatic CLI switch.
- `prior: socket::native::Prior`, `generation: Option<Generation>`, `kept: bool`.
  Paired requires the exact confirmed open generation. Kept only for that
  confirmed kept start. A marked Expected child uses the leave stamp's g even
  when the separate generation is omitted. Pass None for unpinned Expected
  prompts/tools so the owner can return an owed renewal. The stamp is a
  comparison, not permission to write or renew.
- The opaque `Prepared` carries the first reply and its controls. Pending
  rotates on the same exchange. On loss, at most the last known wait can be
  cancelled. The original decision checks and stream handoff apply unchanged.
  A held answer votes once, including suppressed Codex child news. A private
  unheld answer requires clean exit before use. A lost vote is unknown, not
  negative. Output cannot extend the exchange deadline: a late handoff can
  have visible bytes but no confirmed receipt. Never replay it.
- A call that a resting root answered or refused can lose its next step to a
  start: the root's book is gone, and an engine is there or on its way. Before
  any output the provider admits the original request once more, on that engine
  (`Provider::resume`, the CLI's `follow`, 032-996). Without an engine the
  refusal stays, and a refusal by an engine always does.

## Relative Before cwd (032-147)

`Provider::entry_cwd(&self) -> Option<&Path>` supplies the literal absolute
entry directory (`fixture.cwd` in the CLI), not the retained session root.
After routing and original hook validation, only the outbound Before event
resolves relative cwd against that base. This includes Antigravity's nonempty
`run_command` override. Fold `.` and `..` before following links, as in
`shared/deny.ts`. Leave absolute inputs alone. No filesystem lookup here:
106 owns realpath and containment. A missing or invalid base leaves the path
relative, a recognition miss in 117, not a reason to skip turn resume.
Lone surrogates stay unconverted. Both spellings must fit the hook codec.

## Limits and evidence

- Use `stdio` **only** in a dedicated, expendable hook process. Its sole
  helper thread watches host expiry even during blocking callbacks. On
  Antigravity PreToolUse it shortens to 1500 ms after stdin, then switches
  back to the original host deadline before output. Process expiry calls
  `_exit` without flushing or running destructors. Exit 0 before output,
  2 once handing off a waiter wake, including write failure. No signal,
  cwd, environment, umask or descriptor flag changes. The watchdog is joined
  on return. Do not run this inside an owner process or rely on unwinding
  to recover locks, temporary files or child processes. No hard realtime
  guarantee against scheduling or kernel stalls.
- `run(&entry, Streams::new(&input, &out, &err), &mut roots, &mut provider,
  gate) -> Outcome` uses the same loop without process termination. Dedicated
  OS pipes, one reader/writer per end, no buffered competing I/O. Callbacks
  must cooperate. `decision` distinguishes Skipped, Miss, Ended, Silent and
  Output (decision, not receipt). `verdict: Option<bool>` records **only**
  a confirmed echo of that report and vote. None also covers a lost reply.
- TS reads stdin through EOF without a byte cap. This private path rejects
  over 1 MiB or missing EOF by deadline without calling the gate or routing.
  The cap bounds input before parsing; test at limit and limit + 1. H's
  separate grammar and frame limits apply. No general parity claim outside
  these private bounds. Each socket call has at most 2 s. Cancellation is
  cooperative between calls, checked in poll sleeps and pipe waits. Best
  effort cancel of the latest known wait takes at most 100 ms within budget,
  and so does the refusal of a wake that was not printed (032-510).
  A lost reply can leave an unknown token. Expiry is authoritative.
- TS waits for stream callbacks on held text. Native writes unbuffered pipe
  chunks and votes true only on timely complete acceptance by the OS, not
  model display. Up to 2 s for output (also bounds unheld writes); short
  writes can leave a visible prefix. Negative vote or no verdict on failure.
  Immediate effects can survive. No guarantee that a sent vote committed.
  Process death after output can repeat news, as in TS.
- From `rust/`: `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon
  --test daemon_service -- invocation:: native_caller::`. Real scratch sockets,
  inherited pairs and pipes, injected routing, lifecycle and handlers.
  The dedicated child exercises the two pre-tool interrupts.
  No proof of launch, actual writer/engine, durable effects,
  session-root storage, public command or benchmark. Those need assembly.
