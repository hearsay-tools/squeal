# OpenCode process proofs (032-141)

Use [131's Linux commands](../NOTES.md) with `opencode::` after `--`.
No API additions. `Pair::js(1, ...)` evaluates `host.mjs` in the linked
checkout, with the trusted root 0 binding from `Pair::shim_facts`. Only
the SDK is synthetic. `cut` uses the private linked home outside both
worktrees. Rust checks the scratch writer after each named boundary, never
holding a read across a callback, socket or producer wait.

Node's `net.client.socket` diagnostic channel observes only this one host
process. Count connections from the named event, not chunks or elapsed time.
Each exchange opens one socket. Pause before greeting to delay a send. To
hold an answer or verdict ACK, pause after the greeting caused the request
write and keep the readable listener installed until the socket closes.
Nothing injects a response or retries a mutation. `reply` observes the
server frame; SDK output and committed effects are separate assertions.
A lost registration answer leaves the seed owed. A stale vote and disposal
both get Conflict. The replacement's next tool renews and pays its own debt.

## Wake races

[98's TS probes](../../../../../shims/opencode/NOTES.md) used a synthetic
bridge. These tests run the private shim with real service decisions:

- Before wake acceptance, a message cancels the read. The turn is still
  idle, the failure untold and the prompt receives a report from the server.
  After the positive vote commits but before the ACK reaches JS, **the
  server prompt has no report**. The shim transfers its local copy to that
  message once. TS discarded the replaced waiter and could lose that copy.
- An exact echo before SDK rejection consumes the shim's local copy. TS
  re-held it. Without an echo, a refused Stop continuation is carried on the
  next message once. SDK refusal is after shim acceptance, not a negative
  receipt. These are behavioral differences, not D15 wording exceptions.

This does not test a real account, Bun packaging, host display, arbitrary
concurrent cleanup or daemon restart. Disposal is best effort. One early
ungated run left a consumer after a refused Stop; its end reply was not
captured. The test gates both successive prompts on actual cancellation
and checks the disposal reply **and** row removal. It does not claim that
an end racing another operation always wins admission.

The ordinary Stop success case sets project `stop.waitMs: 1500` (2 s total).
In a debug build with the default 0 (500 ms total), the SDK continuation
sometimes did not arrive. Three successful Node 26 producer / Node 22 host
probes used 468, 458 and 485 ms. This is not a timing test or evidence of
release latency. No change to a shim or driver deadline.

## Installed host extension (032-313)

With the frozen pnpm install, `SQUEAL_REAL_HOSTS=1` adds the isolated
`serve` runs to `idle_wake_echo_and_cancellation`. No host is discovered
from PATH. `serve.mjs` runs in the peer Node and loads `runOpenCode`.
`plugin.mjs` runs in OpenCode. It wraps the real client to gate delivery of
an answer or verdict, and the real SDK to pair an exact echo with an HTTP
400. These are controlled orderings, not reports of naturally occurring
400s on a valid turn. The Rust-only CI job keeps the socket scenarios above.
`--release` additionally takes three interleaved pairs of Stop samples.
See `research/wave-10b-host-evidence.md` in spec 032 for the measured cuts.
