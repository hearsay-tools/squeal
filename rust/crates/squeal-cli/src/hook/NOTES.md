# Explicit shell process (032-108)

Private Unix development command, **not** a shipping launcher. No plugin,
install, runtime selection, auto-init or Node hook. One event per process.
Use trusted disposable clones, synthetic settings and non-secret data only.
Follow `squeal-daemon/src/{scratch,service,session_roots}/NOTES.md`, including
stable private ancestors, local flock, no concurrent layout changes, and
`umask 077` in the git child. Do not point at live stores or session files.

## Fixture and smoke calls

From `rust/`, build `~/.cargo/bin/cargo build --locked -j 2 -p squeal-cli
--bin squeal` and the matching `squeal-dev` with `daemon-allocator` as in
service/NOTES. Initialize once per clone (`"$D" init "$C"`). Create a
separate canonical 0700 sessions directory outside the clone and stores.
`F` is the canonical absolute path of a regular single-link 0600 file owned
by the caller. No symlinks. UTF-8 JSON, 128 KiB maximum. Replace **all**
example values, including the package version, with your fixture's values:

```json
{
  "version": "0.1.811",
  "sessions": "/fixture/sessions",
  "cwd": "/fixture/main",
  "dev": "/build/target/debug/squeal-dev",
  "command": "squeal",
  "skill": null,
  "process": null,
  "env": {"CLAUDE_CODE_SESSION_ATTENDED": "1"},
  "roots": [{
    "anchor": "/fixture/main",
    "root": "/fixture/main",
    "home": "/fixture/home",
    "git": "/usr/bin/git",
    "node": "/fixture/bin/node",
    "bundle": "/build/plugins/claude-code/dist/cli/squeal.mjs",
    "env": {"PATH": "/fixture/bin:/usr/bin:/bin", "GIT_NO_REPLACE_OBJECTS": "1"}
  }]
}
```

All keys required. `cwd` is the canonical entry PWD, not payload cwd.
`command` is quoted display text only. `skill` is a kept skill display
string or null (use null for Claude). No copying. `process` is null,
`[pid]` or `[pid,start_ticks,"pid_namespace"]` for the harness. Outer
`env` supplies shell options only (including debug, interactive, project
and waiter flags). Each of 1..32 canonical worktrees must be authorized
separately, including linked roots and any second Claude project. `anchor`
is an initialized root of that clone. The other six fields are literal
socket `Settings` with their own environment including PATH. No inherited
worktree environment. Use absolute UTF-8 paths, executable dev, git and Node,
and a readable matching bundle. Access checks are not a version probe or
a host handshake. Use the same trusted artifacts across calls.

```sh
export GIT_NO_REPLACE_OBJECTS=1
S="$PWD/target/debug/squeal"
printf '%s' '{"session_id":"demo","cwd":"/fixture/main","hook_event_name":"SessionStart","source":"startup"}' |
  "$S" hook --scratch "$F" codex session-start
printf '%s' '{"session_id":"demo","cwd":"/fixture/main","hook_event_name":"UserPromptSubmit"}' |
  "$S" hook --scratch "$F" codex user-prompt-submit
printf '%s' '{"session_id":"demo","cwd":"/fixture/main","hook_event_name":"SessionEnd"}' |
  "$S" hook --scratch "$F" codex session-end
```

Other harnesses: `claude-code` and `antigravity`. Use the corresponding
`squeal-hooks/src/shell/entry.rs` basename without `.mjs` and matching stdin
shape. Close stdin (1 MiB cap). Silent exit 0 includes invalid entry, misses
and first start on an empty store. Debug faults use static text. A Claude
waiter wake uses stderr and exit 2. End does not shut down a daemon. Follow
service/NOTES for pinned shutdown and proof of exit before discarding data.

## Binding and remaining proof

- `main` enters `hook::run` before normal CLI locks. The deadline includes
  setup. `invocation::stdio` arms its watchdog after local fixture and route
  setup. No bound against a stuck filesystem. Host budgets are 2 s, Codex
  end/interrupt 3 s, Antigravity pre-tool 5 s (1,500 ms decision after
  stdin), waiter and slow Stop 3,600 s. `fast_gate` precedes retained lookup.
  The same `SessionRoots` rechecks each routed location.
- `Client: invocation::Provider` opens a start on a prior store via
  `lifecycle::open_with` (`HookOpen`), or a missing interactive prompt
  including first PreInvocation with `Origin::InTurn { primed: false }`.
  Proven offline only: `hook_registration::before_engine` and `handle`
  under the scoped owner with `Presence::down`, `waiter_lock::Offline` and
  `context::forget`. Release before `launch::ensure` (literal dev
  `serve-inherited` and anchor, no bus overrides). Even on registration
  error attempt ensure within budget. No replay or inferred success. A
  lost open or changed live incarnation cannot proceed to Prepare. An empty
  store starts and joins only. End uses `lifecycle::call` without ensure.
- Ensure plus `Register { replace: None }` joins without replacement. Pass
  `Opened(g)` to the paired Prepare, not a second registration. Tool and
  nonquiet main Stop ensure first. Other calls require the existing greeting
  and `Stats.server`, one `roots` row for `worktree_id_of_real_path(root)`,
  active phase and exact registration. No freshness claim. Registered
  prompt checks presence only, then `Prepare(None)` for owner-side renewal.
  Child Stop pins the observed generation, absent is silent. The driver owns
  polls, stream handoff and verdict. No write retries, including lost votes.
- Claude waiter holds `waiter_lock` through grace, output and vote. Poll short
  main snapshots every 100 ms within the original timeout and 10 s grace.
  Pin the first generation, await initial engine admission within grace,
  never switch servers after greeting. Drop leaves a free file; only proven
  absence after full grace allows removal. The owner must enforce the idle
  turn, remaining time and timeout touch, not restart the clock.
- Without an active engine, registered prompt, before, quiet/guarded/slow
  Stop, interrupt, child/fork cleanup and registered waiter work cannot be
  performed via this wire. In particular TS marks a real child leaving
  **before** ensuring if stale. There is no pre-ensure leaving request.
  Require an owner-side follow-up, not a launch, client write or invented
  receipt. No D15 waiver. `--test hook` exercises actual CLI pipes, offline
  writers, a scripted live D socket, injected lost replies and stub dev and
  Node executables. It does not prove live engine decisions, durable votes,
  successful daemon launch or shipping parity. Full service proof follows.

## Ordering a missing socket (032-246)

`Selection::lookup_checked(cancelled)` takes a nonblocking cancellation
probe. Only an unpinned missing/refused socket goes through
`launch::with_private_entry`. Wait before taking either shared lock, within
both the caller's deadline and the lookup's original two seconds. This
orders the probes behind a private Slow issue without taking lifetime as
an owner or invalidating a suspended vote. Under entry, try launch then
lifetime once. Drop all locks before checking the roots again or doing
anything with the returned client. No socket call under entry. A real
launch, teardown or other busy owner still refuses. No Ready fallback.

This is not a lease. The private child must check absence and lifetime for
itself. Entry has no fairness guarantee. Cancellation interrupts contention,
not an in-flight filesystem or socket call. A pinned service still goes
straight to Stats against the same greeting. Drop the selection on failure.
