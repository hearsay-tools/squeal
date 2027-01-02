# Native caller (032-161)

Join in `invocation/exchange.rs` **instead of** the first tag 9 Prepare,
not before it. The tag 12 desk and `squeal-dev private-pair` now serve
[032-197](../../service/NOTES.md#trusted-native-dispatch-032-197).

1. Keep the existing entry checks, canonical retained location, clone check,
   original input validation and Before normalization. The provider chooses
   `Target::Ready(pong)` on that exact server or `Target::Absent` only on
   confirmed absence. Supply `Client { scratch, settings, anchor, dev,
   target, deadline }`, with explicit canonical anchor, trusted absolute
   dev executable and original absolute bound. No discovery, defaults or
   fallback here. Use the same `entry.cancelled` throughout.
2. `client.prelude(op, hook, cancelled)` consumes one client. `op` is
   `Operation::preflight(engine)` or `Operation::{Leave,RecordWait} { engine,
   expected }` with unpinned Prepare. Use the engine selected by Stats or
   `None` for required absence. No private engine. Tag 12 uses
   `["preflight",engine|null,H]`, `["leave",engine|null,stamp,H]` and
   `["recordWait",engine|null,stamp,H]` (032-208). Old tuples are invalid.
   Supply the original registered `Stamp` with no leave mark. The owner
   checks that generation and durable turn again in the actual Main job.
   Keep the returned `(eligible, stamp)` for comparison only. Only an absent
   Preflight may permit launch. After Leave retain its committed mark through
   the separate Preflight. Keep the original server pin across operations.
   No cross-call history epoch here: absence alone cannot exclude an engine
   arriving and retiring between calls. A lost reply authorizes no retry.
3. `client.admit(engine, prior, hook, cancelled)` consumes another client.
   Pass `Some(registration)` for the pinned engine, `None` for an inactive
   peer root or private owner. Use 149's `Prior`, including the exact g on
   paired Prepare or PrepareKept. The owner must independently prove absence,
   settings, priors, pin, turn, any leave mark and any actual owed renewal.
4. Inspect `exchange.reply()` **first**. On Pending replace the entire
   exchange with `exchange.poll(cancelled)?` (includes the delay, and then the
   sleep on a line that the daemon keeps open, 032-1429). Explicit
   `cancel()` consumes it. Rotation checks reject the immediately previous ID;
   the book rejects retired IDs. Poll checks the answer against the original
   admission again, so 166's Codex real child exception belongs in that codec,
   not a generic held-silence rule here. Treat Miss as unavailable, not silence.
5. For `Answer`, retain the exchange with the exact report through shell
   handoff. Preserve `valid`, deadline, cancellation, stream and watchdog
   checks. `verdict(accepted, cancelled)` consumes a held exchange and returns
   **only** the confirmed vote, possibly false. Do not equate an error or EOF
   with a negative vote. `refuse()` is a negative vote before any output, for
   at most 100 ms. `finish()` explicitly abandons without a vote and
   requires successful private exit. Unheld private answers already checked
   EOF and exit before return. No private polling or second pair.

Live steps are bounded by 2 s each and the supplied deadline. Best-effort
cancel targets only the latest known wait for at most 100 ms. Cancellation
is cooperative between calls. A private operation shares at most 2 s across
spawn, output, verdict and reap, including 151's cleanup reserve. A watchdog
exit bypasses Drop. Keep the child-side limits and cleanup in `socket/pair`.
No proof of durable settlement, output, parity or launcher performance here.
