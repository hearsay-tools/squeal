# R6 missing stop warning (032-379)

Researcher, 2026-12-21. The question: why did the first prompt of an
already-open Claude Code session, after `squeal stop --until-start` and with
no new SessionStart, print nothing in R6 when 0.1.812 printed the stop header
([374 Q6](beta-5-r6-stop-cost.md))?

Setup:

- R6 is a release build of `ee03c09f67` (`cargo build --release --locked
  -p squeal-cli`, Rust 1.100.1 from `rust-toolchain.toml`) with the committed
  `plugins/claude-code/dist`.
- S is the committed `squeal--v0.1.812` `plugins/claude-code` bundle.
- Everything ran on one disposable Boat `default` sandbox (4 vCPU, BogoMIPS
  8583.81, Node v24.22.1; the image has no 26.13 or 22.19), for about 12
  minutes. The sandbox was deleted afterwards.
- Each case had a fresh `/tmp` directory with `HOME`, `TMPDIR` and
  `XDG_RUNTIME_DIR` pointing to it. The repository was the 366 fixture:
  `nodeTest` with `x.test.mjs` and `y.test.mjs`, and an empty `node_modules`.
- A throwaway shell driver (not committed) piped Claude Code JSON into
  `squeal hook claude-code <event>` (R) or `node dist/<event>.mjs` (S), with
  `CLAUDE_CODE_SESSION_ATTENDED=1`, `CLAUDE_PROJECT_DIR`, and for R
  `SQUEAL_HOOK_DEBUG=1`. There was no waiter and no `hooks/run` wrapper.
- One temporary diagnostic was added on the sandbox only and then reverted
  (`cmp` against the saved file). It wrote one line per delivery projection
  in `squeal-daemon/src/context/delivery.rs`, around `with_told_start`. Each
  line held the age of the told start and the daemon view's flags before and
  after. It logged no payloads.
- No live state, provider, CI or benchmark was used. No tracked file other
  than this one changed.

## Answer

Nothing is lost on the way to the session. The output projection
deliberately hides the stop for 10 s after the session's told start, and R6
never supplies the evidence that ends that window early. Rust ports
0.1.812's told-start grace exactly (`Header::with_told_start`, TS
`withToldStart`). Inside 10 s of a registration that said "a daemon is
starting", a down view is shown as still starting, and that removes
`stopped` and `untilStart`. 0.1.812 ends the window as soon as the down view
has a heartbeat newer than the told start. R6 writes no heartbeat to the
store, so its stopped view always has `since = None`, and the window always
lasts the full 10 s. The next live hook after the window tells the stop
once. 374's sequence fell inside the window: a 6 s sleep, the stop, and 22
fast hooks.

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Reproduce 374 Q6 | Yes. R6: first cold prompt 0 bytes on stdout, 0 bytes on stderr with `SQUEAL_HOOK_DEBUG=1`, exit 0. The clone spawned. S: 302 bytes, "SQUEAL · the daemon is stopped until `squeal start` at revision 0" | experiment |
| 2 | First lost step | **Output**, in the liveness change: the projection runs and speaks nothing. Not routing, generation, registration debt, admission or acknowledgement | experiment + source |
| 3 | Why it differs from 0.1.812 | The grace logic is the same. The evidence differs: 0.1.812 keeps `worktrees.daemon_heartbeat_at`, R6 leaves it NULL | experiment (rows), source (TS) |
| 4 | Cold clone, active sibling, new session | Cold clone and active sibling: hidden inside the window, told after it. New session: told at its own SessionStart | experiment |
| 5 | Owed failure | Delivered on time, but inside the window its header says "A daemon is starting" instead of the until-start stop | experiment |
| 6 | Deferred or lost | Deferred. The first live hook 10 s or more after the told start speaks it, and the slot becomes "stopped by request" | experiment |
| 7 | Owner, regression | See the recommendation. The owner supplies `Down.since`. Which durable fact to use is a decision | source / inferred |

## Findings

**Q1, Q2: the lost step** (verified by experiment). Each step was checked:

- **Routing.** It ran: the cold prompt spawned the clone, so `Session::connect` ran.
- **Generation and plan.** The stamp was present, so the plan was
  `Plan::Direct` (`invocation/plan.rs`). No fault: with `SQUEAL_HOOK_DEBUG=1`,
  any refusal prints a line on stderr (`squeal-hooks/src/shell/mod.rs:224`),
  and stderr was empty.
- **Admission.** The history decision was `Stopped`, which
  `boundary/ordinary.rs:41-49` admits. The projection then ran: the
  diagnostic wrote lines for it.
- **Output.** The diagnostic shows where the stop disappears:

```text
cold prompt, 6.5 s after the told start:
  before=[down stopped=true until=true since=None]
  after =[down stopped=false until=false starting=true since=None]
same prompt, 18.5 s after the told start:
  before=after=[down stopped=true until=true since=None]
```

`live_change` (`squeal-hooks/src/header/changes.rs:97-117`) returns no change
for a starting view that is not slow, so the hook answers silent.

- **Acknowledgement.** The session's liveness slot was
  `{"startingSince": <SessionStart>}` before the prompt and still after it.
  In the 18.5 s case the slot became `{"state":"stopped by request"}`.

During the live phase every projection read `alive`, and the slot never left
`{startingSince}`. `already_told` treats "validating" as already told against
a start mark (`changes.rs:37-65`). 0.1.812 does the same: `registrationLiveness`
in `liveness.ts` keeps `{ startingSince }`.

**Q3: the difference from 0.1.812.** In TS, `withToldStart` returns the live
view unchanged when `live.since >= startingSince`: "a heartbeat after the
spawn ends the start" (`src/core/presence/views.ts:139-152`, read in source
code). Rust reads `since` from the same row
(`hook_presence/legacy.rs` `state`, `history.rs:120-135`). After the stop,
the `worktrees` rows differed (verified by experiment):

- S: `daemon_started_at` and `daemon_heartbeat_at` are set. The heartbeat
  was about 5 s after the start.
- R6: both columns are NULL.

No R6 code writes `daemon_heartbeat_at`. The only matches in `rust/crates`
are readers (read in source code). `hook_presence/NOTES.md:128-137` says
this: "There is no private stop issuer or durable heartbeat publisher here",
and "As in TS, the header can still show told grace for 10 seconds while raw
presence says stopped". In TS that happens only while the told daemon has
not yet beat. In R6 it happens every time. The S runs could not show the TS
side directly: S's SessionStart printed nothing and registered at a later
hook with the daemon alive, so no told start was stored. Not reproduced: TS
with a stored `{startingSince}` and a stop inside 10 s.

**Q4 to Q6: cases** (verified by experiment, R6). "Age" means time since the
told start, from the diagnostic or from the driver's timeline.

| Case | Inside the window | After the window |
|---|---|---|
| Cold clone, `--until-start` (age about 7 s) | prompt silent, and so are PreToolUse, PostToolBatch, Stop and the next prompt | age 18.5 s: 302-byte header, the same text as S |
| Cold clone, ordinary stop (age about 7 s) | all 5 hooks silent | not run (the same code path) |
| Active sibling live, main held (age 2.1 s) | prompt speaks other news ("first results", complexity) with "A daemon is starting" | age 12.2 s: the until-start header |
| New session s2 after the stop | s2 SessionStart: "registered", then "The daemon is stopped until `squeal start`". Its first prompt is silent, already told | n/a |
| The old session s1 beside s2 (age about 8 s) | silent | n/a |
| Owed failure, stop 4 s after SessionStart | the failure is delivered, but the header says "A daemon is starting; results are as of revision 1" | age about 19 s: the failure together with the until-start sentence |

S: the first cold prompt spoke the stop in the cold, sibling, owed and
ordinary cases. In the new-session case, S's s2 SessionStart told it, and
s1's prompt told it again. None of these S runs had a told start.

## Recommendation

- **This is a D15 difference.** The stop warning is delayed by up to 10 s,
  and inside that window a spoken header names the wrong state ("starting"
  for a held stop, without the `squeal start` remedy). 0.1.812 shows the
  same for a told start only until its daemon writes its first heartbeat.
  The window is narrow: it needs a stop and a read within 10 s of the
  session's spawning registration.
- **Owner: the evidence supplier, not the header.** That is
  `squeal-daemon/src/hook_presence` (`legacy::state`, `Reading::down`), which
  supplies `Down.since`. `with_told_start` and `live_change` are exact TS
  ports. Changing them would also drop the grace for a spawn that has truly
  not started, which task 001-156 and 0.1.357 B1 protect.
- **Decision needed: which durable fact proves that the told start ended.**
  - **(a)** Write `daemon_started_at` and `daemon_heartbeat_at` as 0.1.812
    does. This gives exact parity, but it is a stored-data and lifecycle
    change. In R6's reader those beats also yield `Fresh` and void an
    ordinary mark (`hook_presence/NOTES.md:13-17`). Mixed-version TS
    readers read them too. It needs its own row and review.
  - **(b)** Read the engine's ledger registration, `worktrees.registered_at`
    (`ledger/mod.rs:25`, from `journal/mod.rs:88`). It was 11 ms after the
    told start in the cold run. It adds no schema or stored data. But the
    NOTES say ledger registration "supplies worktree identity, not stored
    daemon beats". Using it as `since` needs an explicit ruling that engine
    registration proves the start ended (styleguide: record a fact where it
    is known).
  - Do not shorten the 10 s grace (a deadline change), advance the consumer
    slot (stored data differs from TS), or let any stop end the grace
    (reopens 0.1.357 B1).
- **Minimum discriminating regression.** Shipping CLI and Claude Code hooks:
  1. SessionStart spawns and registers, and the slot is `{startingSince}`.
  2. After Ready, `squeal stop --until-start`.
  3. UserPromptSubmit about 2 s after SessionStart.

  Assert the until-start title and the slot "stopped by request", told
  once. Add the owed-failure variant: no "A daemon is starting", the
  until-start sentence present. Add the ordinary-stop variant. Controls:
  - a spawn that never reaches Ready inside 10 s, then a stop: it still
    shows the starting grace;
  - a prompt 10 s or more after the told start: told once (passes today);
  - the next prompt: silent.

  Today R6 fails the first assertion and passes the controls. The window is
  10 s, so a prompt about 2 s after the start leaves 8 s of margin.

## Limits and open questions

- One machine class, Node 24.22.1, Linux, Claude Code hooks only. No
  waiter, Codex, Pi or OpenCode. Mostly one run per case.
- The TS behaviour with a stored told start is read in source code, not run.
- In one owed run, a `--serve-live-inherited` process for that root was still
  alive 15 s after `stop --until-start` returned. No hook ran in between. The
  pid was not compared with the pre-stop daemon, so this was not traced. That
  run is excluded from the findings except its after-window row.
- Open: the decision between (a) and (b). Also open: whether Codex and
  Antigravity SessionStart store the same told start (the same Rust path,
  not run).

## Sources

- R6 `ee03c09f67`: `squeal-hooks/src/header/{changes.rs,daemon.rs}`,
  `squeal-hooks/src/shell/mod.rs`, `squeal-cli/src/hook/{mod,provider}.rs`,
  `squeal-daemon/src/invocation/{mod,plan}.rs`,
  `squeal-daemon/src/service/hooks/{call.rs,drive.rs,drive/boundary.rs,drive/boundary/ordinary.rs,lifecycle.rs}`,
  `squeal-daemon/src/context/delivery.rs`,
  `squeal-daemon/src/hook_presence/{display.rs,history.rs,legacy.rs,NOTES.md}`,
  `squeal-daemon/src/{ledger/mod.rs,journal/mod.rs}`.
- `squeal--v0.1.812` (`ace84ed8f3`): `src/core/presence/views.ts`,
  `src/core/delivery/{liveness.ts,register.ts}`,
  `src/core/presence/heartbeat.ts` (`DAEMON_START_GRACE_MS = 10_000`),
  `plugins/claude-code/dist`.
- 011 C9; 032 D15; [366](beta-5-r6-stop-launch.md),
  [368](beta-5-r6-stop-authority.md), [374](beta-5-r6-stop-cost.md);
  `research/wave-7-required.md:45` (the `withToldStart` stop probe).
