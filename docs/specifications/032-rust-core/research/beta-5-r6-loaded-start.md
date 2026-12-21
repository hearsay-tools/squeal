# Beta.5 R6: late startup under load (032-370)

Researcher notes, 2026-12-21. Base `39cac2d234` (356 through `81a5eb9775`).
Measure only. No product, test, timeout or cadence change.

**Recommendation.** The 356 seven-thread failure does not reproduce on an
8 vCPU Boat sandbox: 11 of 11 seven-thread runs passed. Treat it as
unattributed. The design leaves a thin margin, and that margin is the
likely place it broke. A SessionStart against a clone still Starting
spends 1.66 to 1.73 s of its 1.8 s budget on purpose. It sends the intent
only in the last 150 ms. A hook starved for more than about 150 ms there
sends no intent. That falls back to the pre-356 silent miss, which loses a
headless or no-prompt first edit. Before any repair, make the failure
self-describing (per-hook entry, exit and intent outcome) and rerun on the
5100.0 class. No fourth watchdog repair is needed for what was measured.

## Questions answered

| Question | Answer | Tag |
|---|---|---|
| Reproduce seven tests at seven threads on 8 vCPUs | Not reproduced: 8 traced and 3 untraced runs, all 7 passed | verified by experiment |
| The failed case (headless prompt) alone | Passes; same timings as in the suite | verified by experiment |
| Overload outside hook control (exec, teardown) | fork to entry 5 to 31 ms warm, at most 77 ms with a cold page cache | verified by experiment |
| Launch budget | SessionStart total 1660 to 1688 ms warm, 1673 to 1725 ms cold, against 1.8 s from entry and the test's 2 s wall | verified by experiment |
| Lost intent | 64 of 64 intents accepted (plus the expected conflict refusals); none lost | verified by experiment |
| Registration expiry | Intent age at start 1.0 to 1.8 s against a 30 s lifetime; never near | verified by experiment |
| Delayed baseline | Engine ready 0.48 to 0.61 s after Ready warm, 1.16 s cold; the edit comes about 8 s later | verified by experiment |
| Prompt and delivery | Headless prompt 22 to 75 ms; every edit ran and was told once | verified by experiment |
| What caused 356's 2.6 to 3.5 s hooks and headless miss | Not determined: the failing log was not kept and this class did not overload | evidence limit |

## Setup

One disposable Boat sandbox `bx_scbuyw7u`, large type (8 vCPU, 16 GB).
BogoMIPS 5791.3 (Zen 4 EPYC class), against 5100.0 in the 356 runs.
4 KiB `dsync` write 1.0 ms, `/tmp` on disk, Node 24.22.1, Rust 1.100.1,
debug build (the `squeal` binary is 533 MB). The command was 356's own:
`cargo test --locked -p squeal-cli --test startup -- --test-threads=7 --nocapture`.
A background sampler read `/proc/loadavg`, `procs_running` and `ps` every
0.25 to 1 s. There was no other load. Total use was about 18 minutes, and
the sandbox was deleted.

The trace was a throwaway patch, never committed. Each line was one
`CLOCK_BOOTTIME` record holding a label and a path, never a payload. It
covered the hook (entry with fork time from `/proc/self/stat`, the
`ensure_live_or_starting` result, the `Intend` reply, exit, watchdog
expiry) and the in-process daemon (released, Ready and intents taken, each
intent's start and outcome, the engine owner's start steps, and each change
of the engine's published control `revision/ready/pending/files`). Two
unpatched runs and one unpatched cold-cache run gave the same outcome as
the traced runs.

## Finding 1: a sandbox copy without the JS bundle fails 5 of 7 (setup trap)

My first copy had `rust/` but not `plugins/claude-code/dist`. Every run then
failed 5 of 7, at 7, 4 and 1 threads. The four positive cases showed `ran
false, told []`. The stop-after-start control failed with "squeal: daemon
cleanup failed". The trace showed each intent `Registered` in 20 ms, then
the engine owner failed `no worktree Node executable` on every later hook.
The cause is that the hook sends Node only when the bundle exists
(`squeal-cli/src/daemon/settings.rs:56`, `.filter(|_| bundle.is_file())`).
An unpinned worktree with JS hosts then has no Node
(`squeal-engine/src/assembly/config.rs:101-103`). This is a fixture
requirement, not a product loss. It does not match 356's failure, which
passed at four threads on the same sandbox. Any Boat rerun must copy the
committed `dist`. (verified by experiment, read in source code)

## Finding 2: SessionStart while Starting uses 92 to 96 % of its budget by design

- The hook budget is 1.8 s from process entry (`squeal-cli/src/hook/mod.rs:91-100`).
  The watchdog `_exit`s with code 0 at that point
  (`squeal-daemon/src/invocation/watchdog.rs:48`), silent.
- `Session::start` computes its handoff point as the deadline minus 150 ms
  (`provider.rs:36`, `73-90`). `ensure_live_or_starting` keeps polling every
  10 ms. It returns Starting only from that point on (`launch/mod.rs:83-96`).
- Measured over 72 traced SessionStarts: `ensure` returned Starting with
  136 to 150 ms left. `Intend` was accepted within about 5 ms. Exit came
  1652 to 1662 ms after entry. Fork to exit took 1660 to 1688 ms warm and
  1673 to 1725 ms with a cold page cache.
- The test asserts that all SessionStarts of one case finish within 2 s
  wall (`tests/startup/first_edit.rs:307`). The headroom left for exec,
  teardown and the test threads is 275 to 340 ms. A 2.6 to 3.5 s overrun
  needs 0.9 to 1.8 s of delay. The hook cannot cause that inside its own
  run, because the watchdog ends it at 1.8 s from entry. The delay would
  have to come before entry (exec), after exit (reaping and pipes) or in
  the test process. That is overload outside hook control.
  (verified by experiment for the margins; inferred for the 356 overrun)

## Finding 3: how a loaded host would turn into a missed headless edit

This is read in source code and inferred. The 356 failure was not observed.

- If the hook is starved for more than about 150 ms after the handoff
  point, one of two things happens. `live` times out at the deadline
  (`TimedOut`, mapped to a silent miss), or the watchdog `_exit`s with
  code 0 before `Intend` is written. Either way no intent exists. The
  hook's wall time can still be under 2 s, because the watchdog fires at
  1.8 s from entry. So the test's `late_start` passes and its
  `expect_once` fails. That pattern is "a missed headless edit without an
  overrun in that case".
- Without an intent the root has no registration at the edit. The 356
  table shows that the headless prompt and no-prompt paths do not register
  (they were lost on the unpatched hook). So the loss is the pre-356
  behaviour, not a new failure mode of the handoff.
- The daemon-side phases leave seconds of margin on this machine:
  - Ready came 16 to 313 ms after release.
  - Intent start took 0 to 55 ms, against a 2 s attempt.
  - The intent was 1.0 to 1.8 s old, against a 30 s lifetime.
  - The engine was ready 0.5 to 1.2 s after Ready, against an edit at 11 s.
  - Each of these would need a stall several times larger than the 150 ms
    hook reserve to miss the edit.

Ranked for the 356 headless miss: (1) no intent, because the hook was
starved past its 150 ms reserve; (2) an intent start that took over 2 s,
or a Preflight refusal, under load; (3) a baseline published after the
11 s write. Expiry is ruled out by its 30 s lifetime. Each candidate leaves
a different trace: no `Intend` before exit, an `i.end` that is not
Registered, or the first `ready=true` publication after the write.

## Load measured

- Peak 1-minute loadavg over a run: 0.7 to 3.1. Peak `procs_running`: 10 to 14.
- Hook exec (fork to entry, 568 hooks): median 12 ms, max 31 ms. With a
  cold cache: max 77 ms.
- Other hooks, fork to exit: PreToolUse at most 248 ms, PostToolBatch at
  most 436 ms, Stop at most 295 ms, UserPromptSubmit at most 75 ms.
- The 7-thread suite took 28 s. The (setup-broken) 4-thread run took 54 s.

This class with this fixture does not load the host enough to approach
any limit. The 356 overrun needed a much busier host, perhaps a concurrent
build or clippy job, or the slower 5100.0 class. Which one is not
recorded. No load was added here on purpose (standing rule).

## Owner and regression

- **Owner if a repair is ever wanted:** `squeal-cli/src/hook/provider.rs`
  (`HANDOFF`, `Session::start`) and `launch::ensure_live_or_starting`. The
  question is a policy one, so it goes to the coordinator. Should the
  intent be sent at the first Starting observation, with the hook still
  waiting for Ready? The daemon's create-if-absent already lets a normal
  registration win (`service/intake.rs`). The cost is an intent on every
  slow-but-healthy start, instead of only in the last 150 ms. This brief
  authorizes no watchdog or deadline change, and none is proposed.
- **Discriminating proof without load:** a deterministic cut that keeps
  SessionStart from writing `Intend` (for example a test fixture that
  answers its ping only after the deadline). It should show the headless
  and no-prompt cases lose the edit exactly as the unpatched hook did. A
  second cut that delays the first engine publication past the write
  separates the baseline candidate.
- **Test diagnostics (test owner, 356 follow-up):** `late_start` and
  `expect_once` already print `missed` and ran/told. Adding per-hook
  duration, and whether Stats showed a root after Ready, would attribute
  the next failure without a trace build.

## Open questions

- 356's failing output and its machine state (class 5100.0, any concurrent
  cargo job) are not in the repository. Until then the cause stays
  candidate (1) by inference only.
- Not rerun on the 5100.0 class (it cannot be chosen at start), on a release
  build, on Node 22.19, or on Codex and Antigravity.

## Sources

- `rust/crates/squeal-cli/src/hook/{mod.rs,provider.rs}`,
  `rust/crates/squeal-cli/src/daemon/settings.rs`,
  `rust/crates/squeal-daemon/src/launch/mod.rs`,
  `rust/crates/squeal-daemon/src/invocation/watchdog.rs`,
  `rust/crates/squeal-daemon/src/service/{mod.rs,intake.rs}`,
  `rust/crates/squeal-daemon/src/registration/{mod.rs,drive.rs}`,
  `rust/crates/squeal-engine/src/assembly/config.rs`, all at `39cac2d234`.
- `rust/crates/squeal-cli/tests/startup/first_edit.rs` (unchanged, run as is).
- `research/beta-5-r6-start-repair.md` (the 356 report and its seven-thread
  note), `research/beta-5-validation.md` (032-356 and 368 section), spec D16.
- Run data: sandbox `bx_scbuyw7u`, runs `u7a..u7d`, `u4a`, `u1h`, `p1h..p1h3`,
  `p7a..p7h`, `u7cold`, `p7cold` (deleted with the sandbox; the figures above
  are its aggregates).
