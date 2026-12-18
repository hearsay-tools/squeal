# Explicit shell process (032-108)

Private Unix development command, **not** a shipping launcher. No plugin,
install, runtime selection, auto-init or Node hook. One event per process.
Use trusted disposable clones, synthetic settings and non-secret data only.
Follow `squeal-daemon/src/{scratch,service,session_roots}/NOTES.md`, including
stable private ancestors, local flock, no concurrent layout changes, and
`umask 077` in the git child. Do not point at live stores or session files.

## Fixture and smoke calls

From `rust/`, build `~/.cargo/bin/cargo build --locked -j 2 -p squeal-daemon
--features daemon-allocator --bin squeal-dev` as in service/NOTES. Set
`D="$PWD/target/debug/squeal-dev"`. Initialize once per clone (`"$D" init "$C"`).
Create a separate canonical 0700 sessions directory outside the clone and stores.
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
and a readable matching bundle. For a native worktree set `node` to null;
`bundle` must still be absolute. Access checks are not a version probe or
a host handshake. Use the same trusted artifacts across calls.

These synthetic Codex events use one `printf` argument per field. The
arguments form a single JSON object with no trailing newline.

```sh
export GIT_NO_REPLACE_OBJECTS=1
printf '%s' \
  '{"session_id":"demo",' \
  '"cwd":"/fixture/main",' \
  '"hook_event_name":"SessionStart",' \
  '"source":"startup"}' |
  "$D" hook --scratch "$F" codex session-start
printf '%s' \
  '{"session_id":"demo",' \
  '"cwd":"/fixture/main",' \
  '"hook_event_name":"UserPromptSubmit"}' |
  "$D" hook --scratch "$F" codex user-prompt-submit
printf '%s' \
  '{"session_id":"demo",' \
  '"cwd":"/fixture/main",' \
  '"hook_event_name":"SessionEnd"}' |
  "$D" hook --scratch "$F" codex session-end
```

Other harnesses: `claude-code` and `antigravity`. Use the corresponding
`squeal-hooks/src/shell/entry.rs` basename without `.mjs` and matching stdin
shape. Close stdin (1 MiB cap). Silent exit 0 includes invalid entry, misses
and first start on an empty store. Debug faults use static text. A Claude
waiter wake uses stderr and exit 2. End does not shut down a daemon. Follow
service/NOTES for pinned shutdown and proof of exit before discarding data.

## Binding and remaining proof

- `main` enters `hook::run` before JSON command handling. The deadline includes
  setup. `invocation::stdio` arms its watchdog after local fixture and route
  setup. No bound against a stuck filesystem. Host budgets are 2 s, Codex
  end/interrupt 3 s, Antigravity pre-tool 5 s (1,500 ms decision after
  stdin), waiter and slow Stop 3,600 s. `fast_gate` precedes retained lookup.
  The same `SessionRoots` rechecks each routed location.
- `provider/native.rs` captures the original Main prior. `Preflight` can
  disprove it, never replace it. A start or missing interactive prompt uses
  `lifecycle::open_seeded` with `OpenCheck` before ensure. Empty Main is
  ensure-only. Pair the returned generation (`Opened` or `Kept`) with
  admission. Missing noninteractive prompts stay silent. A real departing
  child commits `Leave` before preflight and retains its exact mark.
- Only an eligible preflight permits ensure. Use the pinned Ready or launch
  the explicit dev executable, then `Register { replace: None }`. End never
  ensures. A changed server, replaced engine or lost mutation response is
  terminal. Never replay a vote. On confirmed absence an inherited pair
  can read history and perform guarded writes without creating a service.
  Recorded matches are not proof of the current workspace.
- `provider/slow.rs` captures the main turn before selection. The owner
  records the wait. Keep the original deadline across a change of owner.
- `provider/wait.rs` holds the Claude waiter lock through registration grace,
  output and vote. Grace is at most 10 s from entry, not 10 s of waiting for
  an engine. Keep the original news cutoff, turn and policy across private
  steps. A read-only hint cannot authorize a wake or timeout touch.
- `--test hook_protocol -- dev_hook::` exercises pipes and scripted peers.
  `--test hook_process` uses the same Cargo-built `squeal-dev` and disposable
  stores. Both require `--features daemon-allocator`. Neither exercises an
  installed launcher.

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

### Launch diagnostics (032-325)

`hook_process` can substitute `--scratch-probe=N` for `--scratch`. It binds
one datagram socket next to the synthetic settings file (extension `probe-N`)
inside the private fixture directory. Nonblocking datagrams carry only the
confirmed join (server and registration IDs), native prepare outcome, final
decision and elapsed times. No shell output or settings. No probe on normal
invocations. Only after `stdio` returns and joins the watchdog can the probe
send `complete <server> <registration> <decision> <elapsed-ns>` for a join.
The fixture requires Silent or Output inside the original 2 s, not delivery
to a working pipe. It checks both IDs against the active root on the launched
PID. It never treats missing evidence or exit 0 as success and never submits
a second Register. `--scratch-probe=N:expire` stalls a test session-start
after the prepare diagnostic so the real watchdog exits before completion.
