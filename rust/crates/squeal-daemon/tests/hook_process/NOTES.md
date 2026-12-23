# Private hook process fixture (032-131)

From `rust/` with absolute `N22` (22.19.0) and `N26` (26.13.0) executables:

```sh
export GIT_NO_REPLACE_OBJECTS=1
for node in "$N22" "$N26"; do
  peer=$N22; if [ "$node" = "$N22" ]; then peer=$N26; fi
  SQUEAL_NODE="$node" SQUEAL_PEER_NODE="$peer" ~/.cargo/bin/cargo test \
    --locked -j 2 -p squeal-daemon --features daemon-allocator \
    --test hook_process -- --ignored --test-threads=1
done
```

Linux only, cases ignored by default. Cargo builds `squeal-dev` for both
`hook --scratch` and the daemon. The fixture no longer needs `SQUEAL_BIN`.
Use the committed matching Claude Code CLI bundle for the JS host.
No project dependency install, user bus or plugin rebuild. Requires
`/usr/bin/git`, `/bin/sh`, `/bin/bash`, writable executable local `/tmp`
with flock, private Unix sockets and FIFOs, `/proc`, pidfds and subreaper
support. As in [70](../live/NOTES.md), use trusted synthetic inputs and stable
private paths, no concurrent changes to the layout. Not a sandbox.

## Extending this target

- Add an ignored test in this target, **always** inside `fixture::with_clone`.
  The mutex covers every child, including git, because the subreaper and
  wait queue are process-wide. The callback receives `&mut Pair` with an
  explicitly initialized scratch clone and `roots[0]` (main) and `[1]`
  (linked). Separate homes, entry directories and session environments.
  The synthetic harness PID is the long-lived test process. Git children
  alone set umask 077. No inherited environment or installed runtime lookup.
- `empty_start(pair)` returns `Live` after the real Codex CLI starts the
  clone, joins main, produces two passes and creates no consumer. Or call
  `pair.native(i, harness, basename, payload, sink)` yourself. `i` selects
  entry cwd, **not** payload cwd. Use 108's unmodified
  [shell shapes](../../src/bin/squeal_dev/hook/NOTES.md).
  On each expected new launch, `pair.launcher.wait(n, &mut call)` waits for
  launch number `n` starting at 1. Inspect scratch, then `release()` and
  `call.finish()` before `pair.connect(n, i)`. Never release on a join.
  `Capture` gives exit, stdout and stderr. `Disconnect` keeps the only stdout
  reader until `call.disconnect()`. `Broken` starts without a reader. Both
  loss modes return `out: None`, not an assertion of empty output.
- 032-455: the dev SessionStart has the shipping 032 D16 handoff. Past
  deadline minus 150 ms, a launch still Starting after bind gets one intent
  and the hook ends silently (probe `intended`, completion `<server> intent`).
  The intent opens no consumer; on a usable store the prior Open stands.
  Only `empty_start` (`pair.connect_started`) accepts that evidence, then
  requires the same owner's one active registration. Every other start uses
  the strict `pair.connect`. `pair.launcher.release_held()` admits a launch
  that holds after bind, before the writers, until `pair.launcher.bound()`
  (bounded: the daemon exits 30 s after bind). Both sides are in
  `history/late_ready.rs`; a hold before exec has no endpoint at all.
- `lost_start` checks revision 1 debt **while the launch wrapper holds the
  inherited lifetime lock, before daemon exec**. It closes the reader there,
  then admits the real daemon. The PID in the append-only launch count must
  become that exact executable. No Prepare or vote could reach it before
  the disconnect. Check the same pin and saved seed across the pair, a new
  generation on resume, and the change from primer to header only. These
  checks do not require a refusal. They prove recipient loss, not an attempted
  write, a received verdict or eventual delivery. When the driver can answer,
  use captured prompt/tool calls for the next two eligible boundaries and
  check payment once, then silence.
- After first admission of another root, `pair.bind(&live, i)` records its
  distinct engine registration from pinned stats. `roots[i].edit(value, tag)`
  drives 70's node:test fixture (`broken` fails). `pair.produced(&live, i,
  revision, failures)` requires **new** current results from this registration,
  not restored history. Check JS cwd, pinned Node despite the opposite session
  Node and PATH, registration temp and live child. `debt` checks the saved
  presence and scan at open, not current liveness. `writer::snapshot` reads
  one short transaction. Never hold it over a process or socket wait.
- `pair.shim_facts(&live, i, harness, session, agent)` supplies the exact
  `createClient` binding after checking the engine. `pair.js(i, script, &input)`
  runs that root's explicit Node with JSON stdin, shims directory in
  `process.argv[1]`, one JSON result. `shim.rs` checks Pi and OpenCode
  lifecycle replies against durable generations over the actual socket.
  For host callbacks, inject those facts into [Pi's resolver](../../../../shims/pi/NOTES.md)
  or [OpenCode's binding](../../../../shims/opencode/NOTES.md), with explicit
  directory, worktree, bin and shell path. Let the host adapter set consumer
  fields. Keep one binding through a wait and vote. No event-derived endpoint,
  implicit launch, replay or automatic rebinding on failure.
- `pair.unregister(&live, i)` checks all three writer fences, temp removal
  and rejection of the old pin. It is not SessionEnd. `pair.shutdown(live)`
  requires actual exit 0, no descendants, lifetime release, socket and owner
  directory removal and unchanged fake live files. Call it for each lifetime.
  Linked SessionEnd runs from the changed cwd with both engines, after child
  retirement and offline. No launch, both target consumers and seeds removed,
  unrelated peer generation and debt retained. The live peer still runs an
  edit after the other engine retires.

Command bound 35 s, captures up to 2 MiB per stream. The launch gate waits
3 s for entry, with a 5 s child fuse. Neither extends a native hook's own
budget. See 70 for polling bounds and panic cleanup: only verified children,
retain on uncertain retirement. No protection against kernel stalls or loss
of the test harness itself. No host UI, event-driver parity, shipping launcher,
benchmark, live store or D15 exception claimed.
