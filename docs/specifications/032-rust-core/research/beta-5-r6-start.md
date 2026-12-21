# Beta.5 R6: cold registration after a late Ready (032-352)

Researcher findings for topic "R6 cold registration" in `README.md`.
Source read at `55f4c6ced5` (Rust tree identical to R6 `d4cb0215e1`), R5
`ac1358675531`, and TypeScript tag `squeal--v0.1.812`. Experiments ran on one
disposable default Boat sandbox (4 vCPU, BogoMIPS 6290.5, `dsync` 0.4 ms per
4 KiB write). The sandbox ran for 24 minutes and was deleted afterwards. It
had Node 24.22.1 and Rust 1.100.1 release builds. A second sandbox ran the
stable control on the same driver for under a minute and was also deleted.
Both stayed inside the 30 minute budget.

**Verdict.** A late Ready can lose the first edit's failure on both R5 and
R6. This happens in a fresh worktree when no prompt registers the worktree
before that edit. The cause is the order of registration and edit, not
output. R6's 1.8 s budget narrows the Ready window. We did not observe
R5's half-registered state on R6, but did not rule it out. When R6 had
no session, an interactive prompt before the edit recovered the failure once.

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Does a delayed Ready leave an eligible session unregistered? | Yes. On R6, when Ready comes at or after about 1.85 s from spawn, SessionStart exits silently at 1.80 s. It opens no session and registers no root. The daemon still becomes Ready, with zero roots. | verified by experiment |
| 2 | How do R5 and R6 differ? | Same target delay of 1850 ms: R5 registered and exited at 1907 ms, so its observed Ready was at most about 1.90 s. R6 exited silently at 1802 ms, so its Ready came after about 1.80 s; the poller first saw it at 1925 ms. When the poller first saw Ready at 2.03 s or later, the 2 s host limit killed R5. Twice that kill came after the session open and before root registration. | verified by experiment |
| 3 | Recovery with a prompt? | R6: UserPromptSubmit opens the session and registers the root before the edit. The failure arrives once (injected delays of 1.95 and 2.6 s). R5 in its half-registered state: no recovery, 0 deliveries. | verified by experiment |
| 4 | Recovery without a prompt? | No, on R5 and R6, in a fresh worktree. A real PreToolUse(Edit) came before the write; it exited 0, silent, in 10 ms and registered nothing. The first PostToolBatch after the edit registers the root. The edited test never runs and nothing is delivered. The same sequence on stable 0.1.812 delivered the failure once. | verified by experiment |
| 5 | Exactly once? | Yes, in every run that delivered (7 runs): one delivery across PostToolBatch, Stop and the waiters. | verified by experiment |
| 6 | Disabled-validation control | With `squeal stop --until-start` held, the late Ready, prompt and edit register no root and run nothing. With an ordinary `squeal stop`, the edit lifts the stop and the failure arrives once in this R6 run. The stop rule governs restart. Under the later 011 C4 amendment, a change proven against a prior snapshot also queues affected misses. See [the stop controls](beta-5-r6-stop.md). | verified by experiment |
| 7 | Stable behaviour (0.1.812) | SessionStart does not wait for Ready. It starts the daemon detached on the root. That daemon creates the store and watches the root. PostToolBatch registers an unregistered consumer, and its text lists the known failures. In the stable run, the first PostToolBatch said "registered at revision 1" with the FAIL; delivered once. | read in source code, verified by experiment |
| 9 | Baseline policy | Default in all runs: the seed config has no `baseline` key. The default is `lookup-only` in Rust (`squeal-policy/src/defaults.rs:27`) and in 0.1.812 (`src/core/types/policy.ts:59`). | read in source code |
| 8 | DEV test vs shipping | The failure in parity run `50722575094` left the same state: a fault at 2.000 s, Ready at 2.094 s, no roots. It came from the `squeal-dev` fixture with its own launch barrier and 2 s entry deadline, not from the CLI budget. The shipping CLI reaches that state too (rows R6 s1850 to s2100). | read in source code, verified by experiment |

## Method

The experiment used one throwaway build per revision, never committed. The
build inserted a sleep before `server.ready()` in
`squeal-daemon/src/service/mod.rs`, read from a file under `/tmp`. It also
logged bind, delay and Ready in wall-clock ms. A second throwaway binary
pinged the socket without launching a daemon and printed the `Stats` roots.
A Python driver ran the shipping Claude Code chain:
`plugins/claude-code/hooks/hooks.json`, then `hooks/run` with the native
tail that `squeal-cli/src/update/harness.rs:149-157` writes, then
`squeal hook claude-code <event>`. The binary sat next to the committed
`plugins/claude-code/dist`, as `daemon/settings.rs:21-47` resolves the runner
host. Each foreground hook was killed at its `hooks.json` timeout, and the
waiter ran as an async hook. A 100 ms poller recorded when the daemon became
Ready, when the root was registered, and when a `consumers` row appeared in
`.git/squeal/store.sqlite`.

The sequence was: SessionStart and its waiter at t=0. At t=11 s, an optional
UserPromptSubmit and its waiter. Then a real PreToolUse hook for the Edit
tool naming `x.test.mjs`, sent before the file was written. Then a failing
write to `x.test.mjs`, up to 9 PostToolBatch calls 1.5 s apart, one more,
Stop (`stop`, `stop-slow`, waiter), and a 3 s wait. Each run used a fresh
repository seeded like `squeal-cli/tests/daemon/mod.rs:250`.

The stable control ran the 0.1.812 plugin from `git archive
squeal--v0.1.812 plugins/claude-code`, through its own unmodified `hooks/run`
and the committed `dist`. It had no delay, because stable SessionStart never
waits for Ready. It ran the no-prompt sequence only (row TS n0).

**Delay vs Ready.** The "Delay" column is the injected sleep, a target. The
"Ready" times come from the 100 ms poller and are upper bounds: they are the
first poll that saw Ready. A hook exit bounds the observed Ready from the
other side. A hook that registered saw Ready before it exited. A hook that
failed did not see Ready by its connect deadline. Only R6's last ready log
survived, and it showed Ready 13 ms after bind at delay 0. The comparisons
below use observed Ready, not the target.

The first R5 binary had R6's checksum, because Cargo skipped rebuilding the
older archive mtimes. It was rebuilt after touching the sources, and R5 rows
below come only from the rebuilt binary (different checksum).

## Findings

**SessionStart alone (ms from spawn; "at N" = first poll that saw it).**

| Delay | R6 exit, output | R6 state after 3.5 s | R5 exit, output | R5 state |
|---|---|---|---|---|
| 0 | 48, registered | root and session at 101 | (not rerun) | |
| 1600 | 1648, registered | both at 1734 | (not rerun) | |
| 1750 | 1799, registered | both at 1827 | 1802, registered | both at 1830 |
| 1850 | 1802, silent | Ready 1925, no root, no session | 1907, registered | both at 1953 |
| 1950 | 1802, silent | Ready 2030, none | 2003 killed, silent | session at 2034, **no root** |
| 2100 | 1802, silent | Ready 2134, none | 2003 killed, silent | Ready 2134, none |

**Full sessions.**

| Run | Delay | Prompt | Root registered | Edit | Deliveries | Results |
|---|---|---|---|---|---|---|
| R6 n0 | 0 | no | 0.1 s | 11.0 s | 1 at 12.5 s | fail, pass |
| R6 n1950 | 1950 | no | 12.6 s (first batch) | 11.0 s | **0** | none |
| R6 n2600 | 2600 | no | 12.5 s (first batch) | 11.0 s | **0** | none |
| R6 p1950 | 1950 | yes | 11.1 s (prompt) | 11.3 s | 1 at 12.8 s | fail, pass |
| R6 p2600 | 2600 | yes | 11.0 s (prompt) | 11.3 s | 1 at 12.8 s | fail, pass |
| R5 n1950 | 1950 | no | 2.0 s (start, then killed) | 11.0 s | 1 at 12.5 s | |
| R5 p1950 | 1950 | yes | 12.6 s (first batch) | 11.0 s | **0** | none |
| R5 n2600 | 2600 | no | 12.6 s (first batch) | 11.0 s | **0** | none |
| TS n0 (0.1.812) | none | no | (consumer 12.7 s, first batch) | 11.1 s | 1 at 12.7 s | fail, pass |
| R6 x2600 | 2600 | yes, after `stop` | 12.7 s (first batch) | 11.0 s | 1 at 14.3 s | fail, pass |
| R6 h2600 | 2600 | yes, after `stop --until-start` | never | 11.1 s | 0 (required) | none |

In the lost runs, the first batch after the edit said "registered at
revision 0". The second said "first results in this worktree" with 0 of 1
test file current. Stop said nothing, and the waiters exited silently.
`squeal status` would still have shown the file as not current, so a pull
was honest. The push was lost. In x2600 the worktree already had results
from `squeal start`, and a registration after the edit ran the changed file.
The loss therefore needs a worktree with no earlier results. That is the
cold first-start case, where a slow Ready is most likely
(`beta-5-validation.md` 032-349: one store start spent 340 ms in 33 syncs).

**Why (read in source code, R6).**

- `provider.rs:63-75`: every non-waiter event connects through
  `launch::ensure_live` before the plan. A timeout returns `MISS`, before any
  open or registration.
- `plan.rs:64-71`: UserPromptSubmit with an absent session opens one
  (`Origin::InTurn`). With a present session it is `Plan::Direct`. With
  `interactive: false` (headless or SDK, `shell/mod.rs:56-57`) it returns
  `None` and opens nothing.
- `plan.rs:82`: PostToolBatch is `CheckLaunch`. `provider.rs:226-228`
  registers the root only then, and only if preflight finds it eligible.
- `provider.rs:204-213` with `prepare` lines 231-233: SessionStart opens the
  session, then registers. A host kill between the two leaves R5's
  half-registered state. With a present session, UserPromptSubmit does not
  register (`Plan::Direct`).
- The R6 watchdog of 1.8 s (`hook/mod.rs:75-91`) bounds the connect.
  Measured R6 exits were 1799 to 1803 ms, never killed. R5 exits were 2001
  to 2003 ms and killed.
- `launch/mod.rs:205-208`: the launched daemon gets only the common
  directory. Its settings come from a later `Register`
  (`launch/NOTES.md`). So no daemon-side step can register the root on its
  own.

**Stable (read in source code at `squeal--v0.1.812`).**

- SessionStart never waits for readiness. It spawns `node <cli> daemon
  <root>` detached and returns (`src/core/daemon/ensure.ts:269-274, 320-340`).
- On a fresh store it registers no consumer
  (`src/core/daemon/policy.ts:279-282`). The daemon creates the store
  (`core/daemon/open.ts:235-240`).
- PostToolBatch registers an unregistered consumer and returns the
  registration text with the known failures
  (`src/harness/shared/deliver.ts:49-56`, `core/delivery/register.ts:63, 81`).
- The waiter never registers. It gives up after 10 s
  (`shared/waiter.ts:9-10, 74-75`).
- A held stop prevents the start (`shared/ensure.ts:54-56`).

The stable run confirmed this. SessionStart exited in 64 ms with no output
and no consumer, because the store was fresh. PreToolUse(Edit) took 73 ms.
The edit at 11.1 s was run. The first PostToolBatch at 12.6 s registered the
consumer at revision 1 and printed the FAIL. Stop and the waiters added
nothing. Stable's start is never late in the Rust sense, so this compares
the same session sequence, not the same Ready delay.

## Recommendation for Squeal

Treat finding 4 as a parity and liveness break before cutover, not a
wording difference. Smallest regression test: a real-CLI case in
`rust/crates/squeal-cli/tests/daemon/budget.rs`, with no production switch:

1. Fresh seeded repository.
2. Cold SessionStart whose Ready comes after the budget (it exits silently
   with no root).
3. Send PreToolUse(Edit), then immediately edit `x.test.mjs` to fail.
4. PostToolBatch only, no prompt.
5. Expect exactly one FAIL within a bound. Today it is 0.

Also add a case with a prompt (passes on R6 today). Keep the
`stop --until-start` control.

Holding Ready in the shipping CLI needs a test means that ships no switch.
Examples: SIGSTOP of the `--serve-live-inherited` child while it is still
Starting, or a held store lock. Ready came 13 ms after bind here, so that
hold is not yet proven deterministic. The DEV `Launcher` gate
(`squeal-daemon/tests/hook_process/command.rs`) already produces the same
state for `squeal-dev`.

Owner candidates, in the order the evidence points:

1. 032-349's `squeal-cli/src/hook/provider.rs`
   (`Session::prepare`: CheckLaunch or Open registers after an edit that
   predates registration).
2. The daemon's first registration of a root with dirty files and no
   earlier results.

The parent decides. The repair must keep preflight, `--until-start` and the
lifecycle checks. Cover a kill between open and register too.

## Open questions

- Is the R6 open-then-register cut still reachable at the 1.8 s watchdog?
  Not observed in 3 runs with a target delay of 1.75 to 1.85 s. R6's
  boundary is between an observed Ready of at most about 1.78 s
  (registered, exit 1799 ms) and one after about 1.80 s (silent).
- Exact Ready for each R5 run is known only to the 100 ms poll. Its ready
  log was lost with the sandbox.
- Codex and Antigravity were not run. Codex has no waiter.
- Node 24 ran here instead of the pinned 26.
- Stable ran the same hook sequence, not a deliberately delayed daemon.

## Sources

- `rust/crates/squeal-cli/src/hook/{mod,provider}.rs`
- `rust/crates/squeal-daemon/src/invocation/plan.rs`
- `rust/crates/squeal-daemon/src/launch/{mod.rs,NOTES.md}`
- `rust/crates/squeal-daemon/src/service/{mod,preflight}.rs`
- `rust/crates/squeal-hooks/src/shell/mod.rs`
- `rust/crates/squeal-cli/src/update/harness.rs`
- `rust/crates/squeal-cli/tests/daemon/{mod,budget}.rs`
- `plugins/claude-code/hooks/{hooks.json,run}`
- TypeScript at `squeal--v0.1.812`, as cited above
- `research/beta-5-validation.md` 032-349
- `reviews/beta-5-fixes-r5.md` (parity `50722575094`)
