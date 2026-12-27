# Probe for 032-1063: "unexpected end of file" from `squeal start`

Never merge this branch. It is 4262e13e44 with a probe.

Cause: at the deadline of a question the daemon drops the connection without an
answer (`socket/desk.rs`, `check(end)` after the handler). It counts the
deadline in whole milliseconds, so it can hang up 1 to 2 ms before the client's
limit. `ask` in `lifecycle/native.rs` reads the end of file as "the owner left".
This start launched that daemon, so it gives up. The daemon goes on, and the
next `squeal start` works. `run/live.rs` has the rule for `squeal run` (032-547):
an end of file less than 5 ms before the limit is a time-out.

The probe:
- `lifecycle/native.rs`: `WAIT` is 0.4 s instead of 30 s, so one start crosses
  the limit many times. `PROBE <kind> <us>` is a failed question.
- `socket/client.rs`: listens 0.1 s past the limit. `CLOSED <kind> <us>` tells
  when the connection closed, negative before the limit.
- `slow_copy.rs::probe_early`: another process writes to the store again and
  again. `FIRST` is that start, `NEXT` the one after it.

Run: `cargo test --locked -p squeal-cli --test cli probe_early -- --nocapture`,
with `SQUEAL_NODE` and `SQUEAL_PEER_NODE` set. About 20 s. Three at once are fine.

Result on Linux: 1 of 284 crossings ended with an end of file, 1.13 ms before the
limit: exit 1 and "no daemon could be reached or started for <path>: unexpected
end of file". The next start said "alive" after 0.5 s and the copy was complete.
205 of the 284 were counted without the change in `client.rs`. The Mac run that
showed it first (52125738327, attempt 1) has the same message, but its log does
not hold the daemon's side.

Repair to build: move the rule of `run/live.rs` into `serving.rs` and use it in
both `ask`s. The time-out path of 032-1037 then goes on while the copy moves.
Wanted with this probe: no end of file that is read as "left".
