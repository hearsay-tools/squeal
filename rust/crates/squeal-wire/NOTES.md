# Runner-host frames (032-41)

`test/contracts/wire/frames.txt` is a sequence of protocol examples, not one
session. Each line starts with a literal byte 01. From the repository root,
`pnpm exec tsx test/contracts/wire/generate.ts --write` runs `encodeLine` on
all 22 methods, both notices, five replies and all seven events. The Rust
contract builds its own messages and checks both directions against those bytes.

## Client boundary

- Use `HostStart::request(id)` with `RUNNER_HOST_PROTOCOL` and the expected
  bundle version. `encode_line(message)` includes the LF. For other methods
  use `Message::Request { id, method, args }`, e.g. `Method::Tree` takes
  `[entries, owner]`. `args` holds the arguments, not another array around them.
  The client owns method-specific shapes and request correlation. The codec
  keeps arguments, policy, coverage and success payloads as ordered `squeal_json`
  values. Build objects in the TypeScript producer's order.
- Give only stdout bytes to one `LineReader::default()` per stream. `push`
  returns complete messages in order. It ignores noise up to the first marker
  per line, even non-UTF-8 noise. As in TypeScript there is no line size cap.
  A partial line at EOF is not a reply. Invalid UTF-8 after a marker, bad JSON,
  excessive nesting or an invalid envelope is a `WireError`. Stop using the
  stream on error. A negative reply instead carries `HostError`, whose message
  stays a `JsString` through error projection. `ends` signals host loss.
- Read `HostStarted::try_from(&success)` only for the `start` id. This parses
  the peer's claims, not a verdict. The client must check **both** protocol
  and exact version before trusting `host.node_version`, `platform` and `arch`.
  The `run` in `Event::BeforeForce` is the id for `Notice::Forced`.

## Local stack bound

`MAX_DEPTH` is 128 simultaneous objects and arrays, including the envelope.
This is a local limit, not a wire change. Node accepts deeper JSON. The
recursive `squeal-json` parser's 1,000-level ceiling alone does not bound
stack use by cloning, writing and dropping nested values on a reader thread.
An iterative scan rejects excessive depth **before** building any value.
Tests accept 128 levels, reject 129 and reject 100,000 nested arrays or objects.
Outgoing values are checked before the recursive writer; construct them within
the same bound. There is no truncation or substitution of a shallower value.
