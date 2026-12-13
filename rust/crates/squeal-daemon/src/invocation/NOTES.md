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
       |bytes| gate(bytes)); // 99's gate, or |_| true on ungated entries
   ```

   `roots: impl shell::Roots` must return only validated canonical scratch
   `Location`s for this harness. The gate sees original bytes before parsing
   or routing. Keep its explicit installation and cwd inputs separate from
   the mutable roots object. Neither gate nor provider should log inputs.
2. Implement `invocation::Provider`. `connect(&mut self, call: &shell::Call,
   entry: &Entry, by: Instant) -> Result<Option<Binding>, shell::Fault>` runs
   once on a routed event. Revalidate `call.at` against the authorized clone.
   Use `call.event`, `call.harness`, `call.input.session`, agent (absent =
   `main`), `entry.process` and the original clocks. Only the normalized
   request goes over the socket. The provider owns event-specific lifecycle
   and ensure ordering. In particular open a start with its source **before**
   ensure on a prior usable store. Release a temporary lifecycle owner
   before ensure. Preserve its generation, not a receipt. Do not reseed in
   prepare. `Ok(None)` means deliberate silence (e.g. ensure only, no prior
   store). Use `Err(Fault("..."))` with fixed, non-secret text on a miss.
   No retries of uncertain mutations. Respect `by` and cancellation throughout.
3. `Ok(Some(Binding { scratch, owner, registration, generation, kept }))` supplies
   an owned `Scratch`, ready `socket::Pong`, exact engine registration
   `String` and `Option<squeal_hooks::Generation>` (None resolves at prepare).
   Set `kept` only from `LifecycleReply::Kept(g)` for the paired main
   compact/reload with that exact generation. It is not a delivery vote.
   No client rebind. A new connection for every prepare/poll/cancel/verdict,
   same validated root, server, registration and consumer. Pending replaces
   the last wait ID. Sleep outside socket lanes. Check the original answer
   family and any explicit generation even after polling. Refuse Pi and
   other unexpected variants. Never attach a report to silent output.
   The service must pin the live generation, turn and exact effects to tokens
   and recheck through settlement. An answer is not proof of freshness.
4. `end_session(&mut self, input: &shell::Input, locations: &[shell::Location],
   entry: &Entry) -> Result<(), shell::Fault>` is **instead of** connect.
   End across the ordered distinct clones, under the one entry deadline.
   Lifecycle only, no ensure, launch or engine unregister.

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
  effort cancel of the latest known wait takes at most 100 ms within budget.
  A lost reply can leave an unknown token. Expiry is authoritative.
- TS waits for stream callbacks on held text. Native writes unbuffered pipe
  chunks and votes true only on timely complete acceptance by the OS, not
  model display. Up to 2 s for output (also bounds unheld writes); short
  writes can leave a visible prefix. Negative vote or no verdict on failure.
  Immediate effects can survive. No guarantee that a sent vote committed.
  Process death after output can repeat news, as in TS.
- From `rust/`: `~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon
  --test invocation`. Real scratch sockets and pipes, injected routing,
  lifecycle and handlers. The dedicated child exercises the two pre-tool
  interrupts. No proof of launch, actual writer/engine, durable effects,
  session-root storage, public command or benchmark. Those need assembly.
