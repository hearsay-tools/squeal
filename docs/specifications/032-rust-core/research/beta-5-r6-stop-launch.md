# Beta.5 R6: what a stopped worktree starts (032-366)

Worker findings for row 032-366, written at the parent's request
(2026-12-21) beside the decision 16784 tests. Product at `c6b3c14175`,
tests only. Stable is `squeal--v0.1.812`, run from its committed
`plugins/claude-code` bundle. Everything ran on one disposable Boat `large`
sandbox (8 vCPU, BogoMIPS 8583.83, Rust 1.100.1, Node 26.13.0 and 22.19.0).
It was deleted afterwards. Each case used a fresh `/tmp` directory with
`HOME`, `TMPDIR` and `XDG_RUNTIME_DIR` pointed there. No live host state or
install was touched.

## Summary

| Case | R6 `c6b3c14175` | 0.1.812 | Contract |
|---|---|---|---|
| Ordinary stop, edit, hooks (decision 16784) | runs once, told once | not run, told 0 | R6 is the approved D15 difference |
| `stop --until-start`, then Claude Code hooks | a clone daemon with no root starts at UserPromptSubmit; no root, revision, run or telling; mark kept | no process | C9: the mark blocks every spawn |
| Ordinary stop, tree unchanged, then hooks | a clone daemon with no root starts at UserPromptSubmit | no process | C9: only a changed tree print lifts it |
| `--until-start`, an edit, plain `squeal status` | leads with "the next hook or `squeal start` brings them up to date" | the same line | C9: the held status names no edit remedy |
| `--until-start`, then `squeal hook bind pi` / `opencode` | registration returned, root registered, hold no longer reported, the edit runs | not compared | C9: scope is every harness |

The first row is green. The other four are red tests, held for a separate
repair. The status line is a defect that stable shares, not a D15
difference.

## Tests

`rust/crates/squeal-cli/tests/daemon/restart.rs` (green, commit 1):

- `an_edit_while_stopped_with_no_results_runs_and_is_told_once`
- `an_edit_while_stopped_after_a_pass_runs_and_is_told_once` (the prior
  pass comes from an edit the daemon served through hooks)
- `a_first_scan_is_a_baseline_not_an_edit` (negative: the failing file
  exists before the first registration)
- `a_first_scan_runs_misses_when_the_policy_asks` (positive mirror,
  `lookup-then-run-missing`)
- `stop_until_start_holds_through_the_edit` (negative: mark, no root, no
  revision, no run, told 0)
- `an_edit_while_stopped_under_run_missing_runs_and_is_told_once`
  (positive: both files ran at the first scan, the restart reruns only the
  edit)

Each restart case asserts stored state: one run naming `x.test.mjs` after
the stop, a stored `fail` for `x.test.mjs > edit`, a `start` revision whose
changes name `x.test.mjs` and not `y.test.mjs`, no run or result for
`y.test.mjs`, and exactly one hook output naming the failure across the
PostToolBatch calls and the Stop that follows them.

`restart/launch.rs` and `restart/bind.rs` (red, commits 2 and 3) probe the
clone socket directly (Ping, then Stats) after every step. No `squeal status`
call comes between a step and its probe.

Run, from `rust/`:

```sh
export GIT_NO_REPLACE_OBJECTS=1
PATH=~/.nvm/versions/node/v26.13.0/bin:$PATH cargo test --locked -p squeal-cli --test cli -- daemon::restart --nocapture
PATH=~/.nvm/versions/node/v22.19.0/bin:$PATH cargo test --locked -p squeal-cli --test cli -- daemon::restart --nocapture
```

Results. Before the bind test existed, the nine cases ran on 22.19.0,
then 26.13.0, then 22.19.0: 6 passed and 3 failed each time. The bind case
alone failed on 26.13.0 and on 22.19.0. All ten together on 26.13.0:
6 passed, 4 failed. Commit 1 alone (without the red files) on 26.13.0:
6 passed.
`cargo fmt --all -- --check` and
`cargo clippy --locked -p squeal-cli --tests -- -D warnings` were clean.

## Discriminating controls

Two product mutations were made on the sandbox only and reverted after the
run (`cmp` against the saved file). Both were in
`squeal-engine/src/assembly/plan.rs:266` `publish`:

- Stable parity, so a baseline never counts an edit
  (`if baseline && !warm && (!edited || true)`): both stop cases fail
  (told 0, no run, a `start` revision still names `x.test.mjs`). The four
  controls pass.
- Run every baseline miss (`... && !edited && false`): the zero-results
  case fails (`y.test.mjs` ran), the prior-pass case fails, and the
  first-scan negative fails. The `--until-start` and `run-missing` cases
  pass.

## Launch while stopped (R6)

Probe timeline after a healthy SessionStart and a saved ledger.
`Some([])` means a daemon answered with no roots:

```text
--until-start: after stop None; UserPromptSubmit Some([]); PreToolUse Some([]);
  write Some([]); PostToolBatch Some([]); Stop Some([])
ordinary, unchanged tree: after stop None; UserPromptSubmit Some([]);
  PreToolUse Some([]); PostToolBatch Some([]); Stop Some([])
```

The process is `squeal --serve-live-inherited <repo>/.git` (Pong
`lifecycle: Ready`). Under `--until-start`, `status --json` keeps reporting
`daemon {state: down, stopped: true, untilStart: true}`. In the
decision-16784 case the same rootless daemon is already up before the
write. The root registers only at the first PostToolBatch after the write,
and the revision trigger is `start`. The restart-proven path therefore
does not depend on that spawn.

## Stable 0.1.812, same sequences

A throwaway shell driver (not committed) piped each hook payload into
`node dist/<event>.mjs`, with `CLAUDE_PLUGIN_ROOT` set to the tag's bundle
and `CLAUDE_CODE_SESSION_ATTENDED=1`. Calls to the CLI ran
`node dist/cli/squeal.mjs`. After every step it listed processes whose
arguments named the case directory.

- `--until-start`: after the stop and after UserPromptSubmit, PreToolUse,
  the write, PostToolBatch and Stop, there were no processes.
  UserPromptSubmit said "The daemon is stopped until `squeal start`
  (`squeal stop --until-start`); no edit or Git operation starts one".
- Ordinary stop, unchanged tree: no process after any hook.
  UserPromptSubmit said "The daemon is stopped by request (`squeal
  stop`); a hook starts one at the next edit, or run `squeal start`".
- `--until-start` beside a sibling worktree (stable runs one daemon per
  worktree): only the sibling's daemon and its workers stayed up.

## Held status line

With a live sibling root keeping the clone daemon up, and no hook in this
worktree after the stop, R6 printed:

```text
No daemon is running for this worktree, so these results are as of revision 0, before changes on disk to 1 file (x.test.mjs); the next hook or `squeal start` brings them up to date.
Revision: 0 · e67ab319 + 0, dirty not known
Squeal is still starting in this worktree and has no results yet. ...
Outstanding:
  no daemon has validated; results are as of revision 0; stopped until `squeal start` (`squeal stop --until-start`): no edit or Git operation starts one; `squeal start` starts one
```

0.1.812 printed the same first line with no daemon at all. The line follows
the change on disk, not the daemon: before the write, neither printed it.
Not tested: R6's "Squeal is still starting in this worktree" under a held
stop, where 0.1.812 prints "Known failures: 0; not current: 2 of 2 test
files".

## JS host bind under a held stop

`squeal hook bind <pi|opencode>` (`hook/bind.rs` `pins` calls
`provider::bind`, which calls `Session::connect_at`, then
`launch::ensure_live`, then `register`). No stopped-mark check appears on
that path. Observed after a confirmed `--until-start`:

```text
bind pi:       exit 0, {"endpoint":…,"registration":"78a1c234…","root":…}; Stats root registered; status still untilStart
bind opencode: exit 0, same registration; status --json daemon {"state":"alive","lastHeartbeatAt":…}
write failing x.test.mjs, no hook: revision 1 trigger "interval", one completed run,
  status "FAIL [app] x.test.mjs > edit … current"
```

The probe did not establish whether the stored mark was cleared or only
hidden behind the live heartbeat ("a current start wins over a stop"). The
Pi and OpenCode bundles of 0.1.812 were not run.

## Limits

- Claude Code hooks only for the launch cases. Codex and Antigravity were
  not run. Linux only.
- Negative windows are bounded: 8 s of PostToolBatch calls at 200 ms
  pacing for the first-scan and `--until-start` negatives, and 10 s after
  the edit for bind.
- Test hygiene: with three passing cases in parallel, an exiting daemon
  sometimes recreated an empty `<runtime>/squeal` directory after the temp
  directory was removed (1 to 2 per run, no live process). The fixture now
  runs `squeal stop` on each root, shuts down a daemon with no root, and
  waits for `daemon-lifetime.lock`. That gave 0 leaks in 4 runs. `Repo`'s
  `Shutdown` does not wait for the daemon to exit. Other daemon tests in
  `mod.rs` showed no leak in one parallel run.
