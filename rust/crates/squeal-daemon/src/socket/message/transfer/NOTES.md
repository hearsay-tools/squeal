# Private Slow observation transport (032-233)

Internal only. Same [scratch desk](../../NOTES.md), greeting, change lanes,
canonical D9 envelopes and closed refusal codes. Not a runner protocol,
public client, inherited pair, new listener or authorization. The inherited observer contacts the first Ready service only. Its
`Service::transfer` handler reserves observation capacity before Open and
uses that exact reservation to restore on Finish. Tests use synthetic inputs
and explicitly initialized scratch.

## Sender

Use `socket::transfer::send(&scratch, &ready, window, open, frozen, (&stamp,
selected), || watch.check()) -> io::Result<Result<(native::Route, squeal_hooks::Reply), Refusal>>`.
Start one `observer_proof::Window` at first Ready contact, before freezing.
Use that exact window and incarnation in `Frozen::new`, its `opening()` in
`transfer::Open { settings, hook, clock, secret: a, opening }`. Retain the
original main, unguarded Slow stamp. Supply `Some(&route)` if already known;
`None` allows a receiver-selected first Engine (Pending or Answer), History
(Answer only) or Unbound (Pending only). Neither stamp nor selection travels
in the request. The client checks the original harness and generation. Keep
the same Ready pin, route and original Slow inputs through later controls.

Check cancellation before each exchange. It cannot retract an in-flight
effect. Both calls use the same local deadline and epoch expiry, at most two seconds,
including validation, connect, transfer and replies. Each request is capped
at 256 KiB **including** the four-byte length. Each leg verifies the same
Ready greeting before sending. No retry, re-probe, fallback or inference
from lost replies. A transport error may follow a committed effect.

## Receiver join (032-220/223)

Match `Request::Transfer(transfer::Incoming(result))`:

- `Ok(transfer::Message::Open(o))` (13): literal settings, Slow hook, clock,
  a and opening. In a checked Call use `clock_bytes(o.clock)` and pass the
  original fields to `Transfers::open`. Reconstruct the binding from local
  inputs under exclusion. Only a confirmed burn permits `transfer::echo`.
- `Ok(transfer::Message::Finish(f))` (14): call `Transfers::finish` with the
  server, `f.nonce` and `Some((f.secret, &f.progress))`. For `Err(nonce)`
  pass `None` instead, spending the recognizable nonce even on malformed
  material. Invalid envelopes or unrecognizable nonces never reach this
  handler. No success is legal for malformed material.
- Finish has no root, stamp, hook or authority. After take revalidate the
  retained root, settings, owner, turn, policy, wait, handoff and original
  proof. Use the earlier challenge and packet deadline for admission, not
  for the later wait. Never rebind a selected engine. Win cancellation and
  recheck before responding. Encode `transfer::FinishReply { hook, route,
  stamp }.encode(reply)` from the retained event and checked actual route.
  The desk checks only the possible Slow families, not these retained facts.
