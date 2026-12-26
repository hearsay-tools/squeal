# Inactive-root history admission (032-145)

Inside `service` only, with `daemon-allocator`, on the real scratch clone
owner. No new socket tag, native client, driver or private/offline owner.

```rust
HistoryAccess(service).admit(settings, hook, request, deadline, |ctx| {
    // Build the encoded private reply here, including ctx.epoch().
    // Use ctx.owner and &mut ctx.fence for lifecycle changes.
    // ctx.book and ctx.pins are the authority, not the epoch.
    // Recheck after projection and before effects. No output waits here.
    ctx.recheck()?;
    encode_at_owner(ctx)
})
```

- `settings: &socket::Settings`, `hook: &squeal_hooks::Hook`, `deadline:
  Instant`. Returns `socket::Reply`. Supply the trusted literal settings on
  **every** call. Only Claude Code, Codex and Antigravity. Future transport
  must check the original server incarnation, root routing and total frame
  limit before admission. This layer checks the hook, scratch root, path
  and environment bounds separately. No ambient session inputs.
- `HistoryRequest::Prepare(None)` for unbound prepare without a turn prior;
  pass `Some(&consumers::TurnStamp)` when carrying a durable observation.
  Explicit generation is checked too. Missing pins are allowed only without
  either prior. Resolution under lifecycle exclusion precedes a new Main
  read of the observed turn, followed by a check for rotation or a writer
  in flight. This is not a reservation. Revalidate other priors (even idle
  or counts at the same epoch) and repeat the guards in the actual mutation.
- `HistoryRequest::Bound(epoch)` only for poll, cancel or vote. Pin the
  original private epoch (`h` plus 128 random bits as lowercase hex). Never
  create a new book or enrollment on a control. The driver still must check
  the exact token on that pin, answer family and deadline. Never replay a
  lost reply or transfer a token to the engine. A recheck failure can follow
  a committed prefix. No cross-store atomicity.
- The two halves of a Claude Code or Codex Stop and the vote of a main session
  take turns (`Binding::stop_turn`), taken before the bind, which already refuses
  a writer in flight. The turn is of one session: a vote that waits for the store
  must not hold up the Stop of another (032-995). All three, and the hook before
  a tool (032-997), wait for another requester or a lifecycle change until their
  deadline, a vote at least `VOTE_STORED` (032-942). Other requests still get
  Busy at once.
- A start retires the book, so a vote that comes later is lost and the engine
  tells its report again. The start therefore waits up to 500 ms for a report
  that is held and for a write in flight (`Service::after_votes`, 032-996). An
  offer that did not pass its final recheck was never printed. From the
  reservation on, Stats has a `starting` row, for which a hook waits.
- `History<'_>` shares `Live`'s scratch, settings, owner, book, fence, key,
  pins, deadline, `advance`, `adopt` and `end_child`. No engine handle or
  presence proof. `env` is childless and valid only in the callback. Use
  History reads, never fresh claims, group requests or a fallback after an
  ambiguous live attempt. The caller supplies independent presence evidence.
- Up to 32 history roots **beside** the engine limit, 256 enrollments per
  book. The first caller's settings mint the root's book. A later caller may
  differ as it may from an engine (`hook_inputs`, 032-986); any other mismatch
  refuses. Idle books retire on a supervisor
  tick after 60 s without a matching lookup, including held work. Poll within
  that bound or lose the route. Expiry is not cancellation of an accepted
  write. A history-only clone can then spend the usual 60 s empty before
  stopping. No history row in Stats. Linked sweeps, expiry and shutdown use
  the same gates and Main, Code, Lint fences. A failed drain stops the clone.

`tests/service/history*.rs` exercises this callback with synthetic operations
and real scratch writers. It does not prove delivery, launch or wire parity.
