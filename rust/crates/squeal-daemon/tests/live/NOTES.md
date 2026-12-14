# Clone process proof (032-70)

From `rust/` with absolute `N22` (22.19.0) and `N26` (26.13.0) paths:

```sh
export GIT_NO_REPLACE_OBJECTS=1
for node in "$N22" "$N26"; do
  peer=$N22; if [ "$node" = "$N22" ]; then peer=$N26; fi
  SQUEAL_NODE="$node" SQUEAL_PEER_NODE="$peer" ~/.cargo/bin/cargo test \
    --locked -j 2 -p squeal-daemon --features daemon-allocator --test hook_protocol \
    -- live:: --include-ignored --test-threads=1
done
```

`Rust` runs the socket schedules without Node. `Rust parity` runs the ignored
process case on Ubuntu with both pairings. Cargo builds `squeal-dev`; no
`SQUEAL_BIN`, plugin rebuild, user bus or installed project dependencies.

## Evidence and bounds

* Start with a disposable local clone and one linked root. Git children use
  umask 077. Every driver invocation starts with a cleared environment.
  Four `ensure` clients from the two roots must agree, exactly one reporting a
  launch. Check the same socket, held lifetime lock, ready identity and actual
  executable. Registration passes the **other** Node as the session and first
  PATH hit. Check the project pin inside node:test and in the stored host
  descriptor, plus the test's cwd and registration-specific temp.
* `current` checks phase, outcome counts, revision, notifications and keyed
  SQLite results, not just readiness. At 1, 2 and 3 require failure, repeat
  without another transition, then recovery. Watch the idle host exit. The
  edit at 4 wakes the engine. Inside the passing case, change its imported
  helper before returning. The old run must leave no keyed result or transition.
  Its replacement fails at 5. The store encodes cancellation and completion
  alike; the marker proves the old assertion path finished, not that the host
  delivered its report before cancellation. Engine `live` holds preemption
  and checks that stronger terminal distinction.
* At 6 block the test, let the peer edit and fail, then kill the still-busy
  daemon. A Linux subreaper verifies SIGKILL by `waitpid`, reaps the specific
  old host within 8 s, checks that the test PID disappeared, and requires
  `ECHILD` before restarting. No pidfile, lock takeover or missing socket is
  evidence of death. Check the stale socket and released lock separately.
  Repeat concurrent ensure, reject a delayed shutdown, re-register explicitly,
  recover at 7, and refresh the unchanged peer with its old provenance. Replace
  its registration and reject the old unregister. Require a clean daemon exit,
  no descendants, both distinct first run ids in `runs` for the same root,
  no result for 6, and unchanged live-path sentinels in the disposable clone.
* Driver commands have a 35 s bound. Status polling checks 20 s between calls;
  one final call can add its own budget. No guarantee against hung kernel I/O.
  Keep **all** child-spawning tests in this target under `CHILDREN`. On panic
  the subreaper spends up to 5 s draining only its children, using pidfds and
  checking parenthood before signalling. Only after drain and lifetime ownership
  may cleanup touch this clone's validated socket and private temp entries. If
  retirement is uncertain, retain the fixture. The crash proof needs Linux
  `/proc`, pidfds and subreaper support. No claim for macOS crash cleanup,
  arbitrary detached test groups or an externally killed test harness.

## 032-57 stays open: what the twelve schedules prove

`handoff.rs` consumes `test/contracts/start-handoff/cases.json` in file order.
It invokes production `launch::ensure` with `socket::ping`, real lifetime and
launch locks, and `socket::Server` on the scratch address. The probe controls
**when** a binding is closed, replaced or made ready. The handler counts any
non-ping operation. The lifetime guard spans both bindings. Every schedule
requires `launched == None`, the exact observed phases, no dispatched command
and a ready successor. With an old greeting, an explicit delayed shutdown must
fail the incarnation check and leave the successor serving.

| Case | Socket schedule proven | Additional launcher fact still open |
| --- | --- | --- |
| 1 | Starting twice before ready | Cleared record, live hook claim |
| 2 | Starting, then ready with launch lock released between probes | Registration clears the stored claim between liveness and transaction |
| 3 | Stopping, rebind after observation, ready | Retained predecessor record must not authorize stopping a replacement |
| 4 | Retain old greeting, successor starting twice, ready | Retained shutdown record during startup |
| 5 | Observe stopping, external close, successor starting then ready | With no record, send stop to the proven predecessor only |
| 6 | Observe ready, external close, successor starting then ready | Derive the predecessor from shutdown evidence before its phase changes and stop only it |
| 7 | Stopping, actual missing socket under claim, new binding starting twice, ready | Stored claim survives replacement until registration |
| 8 | Replace and mark ready before returning the old stopping ping to ensure | Same time and version, registration during the decision ping |
| 9 | As 3, distinct endpoint incarnations | Equal start times across versions |
| 10 | As 3, distinct endpoint incarnations | Stored registration token alone distinguishes records |
| 11 | As 4, distinct endpoint incarnations | Retained record with equal time and version |
| 12 | As 4, distinct endpoint incarnations | Retained record with equal time but another version |

A ready endpoint here means server readiness, not a hook registration. The
private daemon has no `start` command, stored predecessor/exit records or hook
claim transaction. It validates one version and generates fresh endpoint ids,
not timestamps. For 5 and 6 the test supplies the stop boundary, **not** a
stop decision. All twelve still need the launcher replay from
`test/cli/start-handoff.test.ts`: real record and claim decisions, exact stop
recipients, zero new lock waiters, no replacement or residual claim, registered
successor and final command output and exit. No TypeScript parity exception.
