# R6 stopped JS clients: Pi and OpenCode under a stop (032-377)

Researcher, 2026-12-21. Source only: no build, test, probe, provider or live
state. Tree `4e1257318f` (R6, after 373). Stable is `squeal--v0.1.812`
(`adaecd7552`). 366 owns the shipping reproduction of the `bind` bypass
([beta-5-r6-stop-launch.md](beta-5-r6-stop-launch.md)), which this file does
not repeat. It answers the JS question left open in
[368 D5](beta-5-r6-stop-authority.md). Every finding here is `read in source
code` unless it is tagged otherwise.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Absent binding | Pi: silence for that event, then a new lookup at the next event. OpenCode: `server()` returns `{}`, so there are no hooks for the instance's whole life, including the PATH setup. | source |
| 2 | Lifecycle-only binding (no `registration`) | `bind` never returns one today. If it did: JS `open` is refused (`NotRegistered`), `prepare` misses locally, and only `endSession`/`endConsumer` work, and only on a live daemon. | source |
| 3 | Stale registration (engine retired by `stop`, or replaced) | Pi re-registers the stopped root at its next event, so an already-open session also bypasses the stop. OpenCode is refused (`NotRegistered` or `Conflict`) and stays silent until it restarts, even after `squeal start`. | source |
| 4 | Registered binding | Works. The generation is durable and checked exactly, so a re-registration cannot take over another instance's consumer. | source |
| 5 | Can a held-stop JS session get the header and owed failures without validation? | **No, not on the current wire.** Only tags 11 and 12 reach a history-only binding, and both decoders refuse Pi and OpenCode. | source |
| 6 | Does option B help JS? | **No.** A rootless history clone is unreachable for JS without changing which harnesses those tags admit. | source |
| 7 | Can it end its own consumer? | Only when a daemon is live (tag 10, no engine needed). When the clone is cold, ending needs a spawn, or it is left to expiry. 0.1.812 wrote the store directly. | source |
| 8 | Recovery after `start`, a lift or a replaced daemon | Pi recovers by itself with no replay or takeover, except that an unconfirmed header can repeat (already documented). OpenCode does not recover inside one instance: a pre-existing R6 gap, D15. | source / inferred |
| 9 | Is the wire frozen? | D3 item 4 freezes the **runner-host** protocol, not the clone control socket. I found no spec line that freezes tags 1 to 16. | spec |

## F1. What actually runs (R6)

**Installed entry** (`squeal-cli/src/update/harness.rs` `entry()`, lines 261 to 320):

- **Pi.** The resolver is
  `run(bin, ["hook","bind","pi",cwd], {timeout ≤ 2000})`. It ignores
  `phase`, and `rust/shims/pi/delivery.mjs:38` calls it for `open`, for
  every `prepare` and for `end`. `pi/NOTES.md` says "No launch on open or
  end", but the shipped resolver can launch on every phase.
- **OpenCode.** `server(input)` runs `hook bind opencode <dir>` once. On
  null it returns `{}`. Otherwise `squealPlugin` keeps that binding,
  unchanged, for the instance's whole life (`opencode/index.mjs:20-31`,
  `session.mjs:57-63`).

**`bind`** (`hook/bind.rs:20-48`, `hook/provider.rs:45-51`) checks only the
opt-in. It then calls `Scratch::ensure_live`, `launch::ensure_live` (spawn or
join), and Stats. With no engine, it sends `Register`, and returns
`engine.ok_or(MISS)`. The result is all or nothing: there are no
lifecycle-only pins. The shell path gates `Register` on the daemon's
Preflight (`provider.rs:244-247`, "if eligible { register }"). `bind`
has no such gate.

**JS wire** (`rust/shims/client/socket.mjs:120-122`). The JS client sends
only tags 7, 9 and 10:

- **Tag 9** (`Request::Hook {root, registration, hook}`) goes to
  `service/hooks.rs:233`, `registry.active(root, id)`. With no engine it
  answers `NotRegistered`; with another engine, `Conflict`
  (`registry.rs:145-150`). On the client, `protocol.mjs` `engine()`
  rejects a missing registration before any I/O.
- **Tag 10** (`HookLifecycle {root, hook}`) carries no settings. An `Open`
  with no engine reaches `supplied.ok_or(Refusal::NotRegistered)`
  (`service/hooks/lifecycle.rs:159`). `EndSession`/`EndConsumer` go
  through `hook_registration::handle` with no engine.
- **Tags 11 and 12** are the only routes with settings that reach a
  `History` binding (`open_inactive`, `Operation::Admit {engine: None}`).
  `socket/open.rs` `decode` and `socket/native/mod.rs` `valid_for` accept
  only `ClaudeCode | Codex | Antigravity`.

**Stop** (`lifecycle/native.rs:410-500`) sends `Unregister` for this root
only. Siblings keep the clone. A rootless clone exits after `EMPTY` (60 s,
`registry.rs:26`).

## F2. State by state

| Binding | Pi (resolves at every phase) | OpenCode (one load) |
|---|---|---|
| Cold, held stop, new session | `bind` spawns and registers: the 366 bypass. | Same, once at load. |
| Already open at `stop` | Next event: `bind` joins the clone, or spawns it after 60 s, finds no engine and registers again. **Validation resumes for the stopped root.** The durable generation still matches (`requester`, `service/hooks.rs:173-206`), so the session carries on. | Its pinned registration is retired, so tag 9 is refused. Silent, no bypass, no stopped header. |
| After `squeal start` | Joins the engine that `start` registered. Recovers. | The pinned id differs, so `Conflict`. Silent until OpenCode restarts. |
| After a replaced daemon | New `server` pin at each lookup. Only the paired start requires the same server (`delivery.mjs:41`). Recovers. | The greeting `server` pin no longer matches, so every call misses. NOTES: "Rebind ... externally", which the entry never does. |
| End | `end()` needs a known generation, then resolves `end`: today a spawn and register just to end. | `session.deleted` and `dispose` send tag 10 on the pinned server. They work only while that server lives. |

**Generation takeover.** `requester` admits a prepare only for the durable
consumer's harness and exact generation. Anything else is `Conflict`. A
new registration enrolls a new in-memory receipt slot (`receipts/mod.rs:105`)
for that same consumer, and durable delivery state carries over. One case
can repeat news: a header that was handed out but not confirmed. That case
is already accepted in `pi/NOTES.md` ("an uncleared header may repeat"). The
no-replay claim is `inferred`, because it was not run.

## F3. What 0.1.812 requires

`pi/session.ts` and `opencode/bridge.ts` deliver inside the host process,
straight from the store (`withContext`, `registerAndHandOver`). `ensure()`
returns `"stopped"` before any spawn (`shared/ensure.ts:46-56`, `stopHeld`),
and `deliver` calls `ensureIfStale`, which also starts nothing while a stop
holds. So during a stop, 0.1.812 JS hosts deliver:

- the registration and stopped header,
- owed failures,
- the session end,

and they start no process. Both hosts retry at their next event, so
OpenCode recovers after `start` as well. This is the D15 bar for lifecycle
and side effects.

## F4. Options A and B (368) for JS

- **B** (a history-only clone process) serves the shell harnesses only.
  For JS it gives silence: option C.
- **A** (an in-process history owner in the CLI) also serves only the
  shell CLI. The JS answer and vote travel on the JS client's own tag 9
  exchange, after host acceptance (`delivery.mjs:131-143`,
  `opencode/session.mjs:145-149`). `bind` is a subprocess that exits before
  that acceptance, so it cannot hold a vote. The shell CLI can hold one,
  because it votes after writing its own stdout.
- **Shell-only native state.** Native operations also carry shell
  invocation stamps (`plan::plan`). `LiveRoots` "admits only the three
  shell harnesses" (`bind.rs:21`), and `Prior::accepts` for `Paired` names
  only shell events.

For JS parity, then, under either A or B, the daemon must admit JS on a
history binding:

- either tags 10, 11 or 12 accept Pi and OpenCode with settings,
- or tag 9 resolves to the History binding when no engine exists.

Either one changes the shims and the client. No protocol is designed here.

**Freeze (spec).** D3 item 4 lists "the marker framing, the 22 methods,
2 notices and 7 events": the daemon-to-runner-host protocol. The clone
socket is private and locked to one version: the greeting checks the exact
version and clone, `socket/NOTES.md` says "No change to the runner-host
protocol", and `squeal-hooks/NOTES.md` is titled "Private hook exchange v1".
I found no spec or status line that freezes it. D15 still governs what is
observable, so the change is Rust-internal and needs no D3 approval. It is
still a design row, not a patch.

## Recommendation

1. **Ship the `bind` gate first. It needs no approval: it restores C9.**
   - **Owner:** `hook/provider.rs` `bind`, with `hook/bind.rs`.
   - **Engine already registered.** If a Ready owner's Stats already show
     an engine for this root, return its pins. Do not register.
   - **Otherwise, run the read-only gate of 368 D1** before
     `ensure_live` and `Register`, whether or not a daemon answers. JS
     cannot reach the daemon's Preflight.
     - Hold: return `null` for `untilStart`, an equal print, a print that
       failed or is `None`, a legacy shadow, or an unsafe mark.
     - Lift: for an ordinary mark whose print differs, use the file-only
       cold lift (368 D1, second bullet) under the mark's flock and inode
       compare, then launch and register. This is the authority that
       `squeal start` and 0.1.812 already use.
     - `tree` null: hold until 368's adoption decision.
   - **Result:** Pi is silent while stopped and recovers by itself.
     OpenCode loaded while stopped gets no hooks until it restarts. An
     OpenCode instance already open stays as it is today: silent, no
     bypass. It is the smallest change that stops validation, and it
     changes no wire, shim, Register or stored data.
   - **Freeze:** the shim and client files stay as they are.
   - **Out of scope:** do not move the stop check into the daemon's
     `Register`. `squeal start`, `squeal run` and `status --wait` also
     call `Register` (`lifecycle/native.rs:358`, `run/live.rs:49`,
     `status_wait/live.rs:71`), and their stop behavior was not checked.
2. **Needs a human decision (D15).** Under item 1, a stopped JS session
   loses three things 0.1.812 delivers:
   - the stopped header,
   - owed failures,
   - its session end, when the clone is cold (left to expiry instead).

   The choices are a recorded D15 waiver, or a JS history route (F4), which
   is a separate design row.
3. **Separate pre-existing D15 gap.** OpenCode does not rebind after
   `start` or after a replaced daemon. TS recovers at the next
   `chat.message`. Owners: the OpenCode `entry()` and `opencode/session.mjs`
   (a fresh lookup on a refusal). This needs its own row.

## Shipping-level tests (for the repair row)

Use the shipped CLI and the installed `entry.mjs` resolvers (as in 366's
`restart/bind.rs`, which is not in this tree). After each step, probe the
socket and Stats, with no `status` call in between.

1. `--until-start`, then `bind pi` and `bind opencode`: null, no process,
   no root. The same with a Ready sibling: no Register.
2. Ordinary stop with an equal print: null. After an edit: lift, register,
   one run.
3. Pi already open at `stop`: the next `run`, `boundary` and `end` start
   no validation and leave no root. After `squeal start`, the same session
   delivers with the same generation, and the header is said no more than
   once.
4. A second Pi instance with another generation: `Conflict`, and the
   first keeps its consumer.
5. OpenCode open at `stop`, then `start`: today it stays silent. Record
   this as KNOWN under item 3.
6. Negative control with no mark: `bind` registers.

## Open questions

- Whether the D15 loss in item 2 is waived, or a JS history route is
  built.
- Whether the gate should return lifecycle-only pins, so that a session
  open at stop can end on a live daemon. That would need `bind`'s output to
  allow `registration: null`, and OpenCode would need to stop ending by a
  null generation (`session.mjs:82`).
- The no-replay claim after re-registration rests on source reading; it was
  not run.
- `squeal run` and `status --wait` under a stop were not checked.

## Sources

- R6 `4e1257318f`: `rust/crates/squeal-cli/src/{update/harness.rs,
  hook/{bind,provider}.rs, lifecycle/{stop,native}.rs}`;
  `squeal-daemon/src/{service/{mod,hooks,registry,preflight}.rs,
  service/hooks/lifecycle.rs, socket/{open.rs,message.rs,native/mod.rs,
  NOTES.md}, receipts/mod.rs}`; `squeal-hooks/{NOTES.md,src/lib.rs}`;
  `rust/shims/{pi/{index,delivery}.mjs,pi/NOTES.md,
  opencode/{index,session}.mjs,opencode/NOTES.md,
  client/{index,protocol,socket}.mjs,client/NOTES.md}`.
- `squeal--v0.1.812`: `src/harness/{pi/session.ts,opencode/bridge.ts,
  shared/{ensure,owed,deliver}.ts}`.
- Specs: 011 C9; 032 D3, D15, D16; 366
  ([stop-launch](beta-5-r6-stop-launch.md)); 368
  ([stop-authority](beta-5-r6-stop-authority.md)) D1, D2 and D5.
