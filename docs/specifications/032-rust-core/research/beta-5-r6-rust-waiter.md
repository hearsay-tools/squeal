# R6 Rust waiter across stop (032-392)

Researcher, 2026-12-21, at `e02f4f0e07`. The question: what does the
shipping Rust Claude waiter do with a slow failing node:test pending at
EndTurn when `squeal stop` follows the waiter arming, or comes before
EndTurn? Stable behaviour is 390's, read from
`git show 938582036e:docs/specifications/032-rust-core/research/beta-5-r6-idle-wake.md`
(cases A1, A2, B2, C, D). This file reports the Rust side and a boundary
for a fix. It makes no product change.

Setup:

- R6 is a release build of `e02f4f0e07` (`cargo build --release --locked
  -p squeal-cli`, Rust 1.100.1, 48 s) with the committed
  `plugins/claude-code/dist`, Node 26.13.0 from nodejs.org as `SQUEAL_NODE`
  (canonical path, first on `PATH`), `pnpm install --frozen-lockfile`.
- One disposable Boat `large` sandbox (8 vCPU, BogoMIPS 8583.83), created
  11:46Z and deleted 12:00Z.
- Each case had a fresh `/tmp/r392-<case>` with `HOME`, `TMPDIR`,
  `XDG_RUNTIME_DIR` and the XDG dirs inside it. Fixture: a git repository
  with a `nodeTest` project `app`, `x.test.mjs` and `y.test.mjs` passing,
  coverage off, the default policy (`lookup-only`).
- A throwaway Python driver (not committed) piped Claude Code JSON into
  `squeal hook claude-code <event>` with `CLAUDE_CODE_SESSION_ATTENDED=1`,
  `CLAUDE_PROJECT_DIR` and `SQUEAL_HOOK_DEBUG=1`. As `hooks.json` does, it
  started `waiter` in the background at SessionStart, UserPromptSubmit and
  every Stop, and ran `stop` and `stop-slow` beside it. It read
  `store.sqlite` read-only between steps, except where P and P2 say.
- Common prefix: SessionStart, 4 s, UserPromptSubmit (its waiter W1 arms),
  PreToolUse Edit, x rewritten to fail after 6 s, PostToolBatch, 1.5 s. x is
  then `running` at revision 1, key `ba18492b…`.
- n = 1 per case. No live state, provider, CI or benchmark. No tracked file
  other than this one changed.

## Answer

The owed file survives a stop in the Main turn row, but two other things are
lost, and either one alone stops the idle wake that stable gives:

1. **The waiter is lost.** A waiter that armed before the stop exits 0 with
   `squeal waiter hook: hook unavailable` 0.1 s after `squeal stop` returns
   (6 of 6 stop cases), before any start. Nothing re-arms it until the next
   prompt or Stop.
2. **The pending handover is lost.** The stop turns x's `pending` from
   `running` to NULL at the same key, with no result. Stable records
   `queued`. After `squeal start` the new engine does not run x, so nothing
   is ever told, not even at the next prompt. 394 owns this part.

The prompt waiter does arm at the prompt, before Stop. A waiter that arms
while stopped stays alive across `squeal start`.

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | No-stop control | W1 wakes, exit 2, `FAIL [app] x.test.mjs > edit`, 4.8 s after EndTurn, no prompt | experiment (N) |
| 2 | Stop after arming (A1, A2, C, R) | W1 exits 0 silent 0.10 to 0.11 s after the stop. No wake after start in 20 s. The next prompt prints 0 bytes | experiment |
| 3 | Stop before EndTurn (B2) | W1 exits 0.1 s after the stop. EndTurn then stores an empty idle set, because x is no longer pending. No wake, no later telling | experiment |
| 4 | Stored phase, idle set, keys | `meta turn:` holds `idle`, `testFiles` [x], key `ba18492b…`, revision 1 after EndTurn, unchanged through stop, 12 s stopped and start | experiment (A1b) |
| 5 | Pending | `running` to NULL at the stop, no result row. A store patch back to `queued` is read by the new engine ("1 queued") and cleared to NULL without a run | experiment (A1, P, P2) |
| 6 | Process lifetime | The engine process exits at the stop. W1 dies with it. A waiter armed while stopped launches or joins a history-only process and lives on across start | experiment (P, B2) |
| 7 | Generation | `dev.consumer-generation` and `dev.consumer-turn` unchanged across stop and start | experiment (B2b) |
| 8 | Lock | W1's lock file stays after its exit (flock released). Acquire is a try-lock that never waits | experiment + source |
| 9 | Votes, receipt expiry | No Wake was offered in any stop case, so no vote or receipt arose. Not determined beyond that | experiment |
| 10 | Shipping vs scratch | Shipping pins one Ready owner for the whole wait and quits on any poll error. The scratch route that survives absence (032-211) is only in `squeal_dev` | source |

## Findings

**Q1 to Q3: cases** (verified by experiment). Times are seconds from the
driver's start. The stop came 1 s after EndTurn in A1, A2, C, R, P, P2.

| Case | Sequence | Waiter | x | Told |
|---|---|---|---|---|
| N | EndTurn, no stop | W1 wake at 12.1 (EndTurn 7.3) | fail result | by W1 |
| A1 | `stop --until-start`, 12 s, `start` | W1 exit 0 at 8.64 (stop 8.53) | NULL at stop, never runs | never, prompt silent |
| A2 | as A1, ordinary `stop` | W1 exit 0 at 8.56 (stop 8.45) | the same | never |
| C | as A1, no start | W1 exit 0 at 8.68 (stop 8.56) | NULL | never |
| B2 | `stop --until-start` at 7.54, Stop, Stop, 12 s, `start` | W1 exit 0 at 7.65. Stop waiter W2 lives until the next prompt | NULL before EndTurn | never |
| R | A1, then a fresh waiter after start | fresh waiter alive 15 s, no wake, exits at the prompt | NULL | never |
| P | A1, store patched to `queued` while stopped, waiter armed while stopped, `start` | waiter alive through start, no wake, exits at the prompt | "1 queued", then NULL, no run | never |
| P2 | as P, the waiter armed only after start | the same | the same | never |

P and P2 change the store by hand in the stopped window, with no process
holding it. They emulate stable's handover to separate it from the waiter.
They are synthetic and not shipping behaviour.

**Why the waiter dies** (read in source code, timing verified by
experiment). `squeal-cli/src/hook/provider.rs` `prepare` takes the waiter
lock, waits up to 10 s for the consumer's stamp, connects to one Ready
owner and calls `admit_ready` with `Prior::Expected(stamp)` and the
generation pin. `invocation/exchange.rs` `prepare` then loops
`exchange.poll` while the reply is `Pending`.
`invocation/native/controls.rs` `poll` sends each Poll to that same
`Target::Ready(owner)` on the first `Route`. Any error ends it: it tries one
Cancel and returns the error, and `exchange.rs` maps it to `MISS`, so the
process exits 0. The engine process was gone after every stop (`ps`: no
`--serve-live-inherited` for the root), so the next Poll fails in transport.
032-65 reports that the stop also retires the engine's Wait book. Either way
the waiter treats a retired owner as a fault. It cannot tell explicit
retirement from silence, and it has no path to a later owner.
`Exchange::idle_step` and `select_history_idle`, which re-select after
confirmed absence, have one caller:
`bin/squeal_dev/hook/provider/wait.rs:278-285`.

**Why it is not a pending-only problem** (verified by experiment). In P and
P2 the turn row still owed x at the same key and a waiter was alive across
start. Neither woke, because the engine cleared the patched `queued` mark
without a run. So the handover (394) is required before any waiter can
deliver, and a stopped-before-arming waiter (P) shows that a live waiter is
not enough on its own. The reverse also holds: with a correct handover, W1
in A1 is already dead before start. No run in this probe shows a Rust
waiter delivering after a restart, because no result ever landed.

**Waiters and the prompt** (verified by experiment, effect inferred).
A waiter from an earlier turn (R, P, P2, B2) exits with `hook unavailable`
0.1 to 0.2 s after the next UserPromptSubmit. Stable keeps that waiter and
lets it read the new turn (390 Q5). The prompt's own waiter takes over in
Rust. Acquire is a try-lock (`waiter_lock/mod.rs` `probe`: "never wait for
the holder"). So if Claude starts the prompt's waiter before the old one
exits, the new one gets `None` and exits silently. That turn then has no
waiter until its Stop arms one. Not probed with concurrent spawns.

**Told-start grace** (verified by experiment, for decision 22294, not
worked on here). In B2b the stop notice was never spoken. `liveness-told`
was `{"startingSince": 1797854316050}` (the SessionStart registration).
The first Stop after `stop --until-start` ran about 9.6 s after it, inside
the 10 s grace. It was silent and ended the turn. No hook ran while stopped
after the window. Assertions were kept.

**Other observations.** `stop-slow` printed `hook unavailable` in 9 of its
12 runs across the 10 logs (not in N, A2 or R). Each was beside a silent
`stop` that ended the turn. Not traced.

## Recommendation for Squeal

The durable debt is already right: the Main `turn:` row holds the idle set,
keys and revision through stop and start, with the same generation. A fix
should make the waiter follow that row, not the engine it first bound to.
The boundary below suits Claude, Pi and OpenCode alike. JS owners 384 and
385 apply it to their own waiters.

1. **Owed set and authority.** The owed set is the Main turn row and its
   keys only. A waiter may deliver only under the original consumer
   generation, durable turn and policy (the peer Wait rule in
   `drive/idle/NOTES.md` 032-230). A new engine after `squeal start` is a
   new owner to re-select, not a pin to follow. Refuse a changed
   generation or turn.
2. **Re-select only from Pending.** When the owner retires or goes silent
   while the reply is still `Pending`, nothing has been offered. Re-select
   instead of exiting. Once a Wake answer is in hand, keep today's rule:
   output once, vote once, and a lost vote is unknown, never replayed. A
   lost offer stays owed in the turn row (20370).
3. **Retirement vs silence.** Retirement (a refusal or an answer that says
   the engine is gone) re-selects at once. Silence (a transport error)
   re-selects only after confirmed absence (a failed ping), never on one
   lost reply.
4. **No process while stopped.** While no Ready owner exists, use the
   032-211 read-only selection: one Main snapshot, sleep for at most 250 ms
   outside ownership, then select again. It starts no clone, engine or
   validation, and does not count as use of a history-only process, so the
   last History's 60 s lifetime is unchanged. The waiter's own 3540 s
   budget is unchanged.
5. **Lock.** Keep the waiter lock through re-selection, so the 10 minute
   waiterless rule treats the session as waited for, as in stable. Decide
   separately whether a new prompt's waiter should take over from an old
   one or wait briefly for it (the try-lock race above).
6. **Order.** 394's handover must land first or together. A waiter fix
   alone delivers nothing, because x is no longer pending and would be
   trimmed.

**Minimum discriminating regression** (shipping CLI, the fixture above):
A1 and B2 must each wake exactly once with the FAIL after `squeal start`,
silent before it. A2 must wake the same way. Controls: N wakes (passes
today). C, with no start, stays silent, and the turn and consumer are kept
(passes today). 390's D, with a key moved while stopped, gives no idle wake
and delivers at the next prompt. Assert no `--serve-live-inherited` process
for the root while stopped and no waiter left after the wake. Today A1, A2
and B2 fail at "W1 alive after the stop" and at "x queued after the stop".

**Decisions.** No new contract is needed for steps 1 to 4: stable already
waits with no daemon and reads the store every 250 ms (390). Two points
should be confirmed by the coordinator: that a waiter alive through a
`--until-start` hold for up to its 3540 s budget is acceptable under 20370,
since it is a hook process and not a history-only process; and the
prompt-time takeover in step 5.

## Limits and open questions

- n = 1 per case, one machine class, Linux, Node 26.13.0 only. Claude Code
  hooks only. Pi and OpenCode are not run (384, 385).
- Not determined: whether a Rust waiter would deliver after a restart once
  394 lands. No run produced a post-start result at the owed key.
- Not determined: vote and receipt-expiry behaviour across a stop. No offer
  occurred.
- The prompt takeover race is inferred from source and exit times, not
  probed with concurrent spawns.
- `stop-slow`'s intermittent `hook unavailable` is not traced.

## Sources

- R6 `e02f4f0e07`: `squeal-cli/src/hook/{mod,provider}.rs`;
  `squeal-daemon/src/invocation/{exchange.rs,plan.rs,NOTES.md}`,
  `invocation/native/{mod,controls}.rs`; `squeal-daemon/src/waiter_lock/mod.rs`;
  `squeal-daemon/src/service/hooks/drive/idle/NOTES.md`;
  `squeal-daemon/src/bin/squeal_dev/hook/provider/wait.rs`;
  `squeal-hooks/src/shell/{entry,mod}.rs`; `plugins/claude-code/hooks/hooks.json`.
- 390 report at `938582036e`; 032 D15 and decision 20370; 379
  (`beta-5-r6-stop-warning.md`) for the grace mechanism.
- Probe: driver and ten raw logs kept in task scratch, not committed.
